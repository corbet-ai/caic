//! The contract's rules, one by one: each refusal below differs from an accepted example in
//! exactly the named point.

use caic::work_contract::{SCHEMAS, validator};
use serde_json::{Value, json};

fn read(message: &str, side: &str) -> Value {
    let path = format!(
        "{}/fixtures/work-contract/{message}.{side}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(&path).expect("example is readable"))
        .expect("example is JSON")
}

fn accepts(message: &str, value: &Value) -> bool {
    let (_, schema) = SCHEMAS
        .iter()
        .find(|(name, _)| *name == message)
        .expect("known message");
    validator(schema).unwrap().is_valid(value)
}

/// The good example with `edit` applied to it.
fn changed(message: &str, edit: impl FnOnce(&mut Value)) -> Value {
    let mut value = read(message, "good");
    edit(&mut value);
    value
}

fn remove(value: &mut Value, pointer: &str, field: &str) {
    let object = value.pointer_mut(pointer).unwrap().as_object_mut().unwrap();
    assert!(object.remove(field).is_some(), "{field} was not there");
}

#[test]
fn each_good_example_is_accepted_and_each_bad_one_is_one_repair_from_it() {
    for (message, _) in SCHEMAS {
        assert!(accepts(message, &read(message, "good")), "{message} good");
        assert!(!accepts(message, &read(message, "bad")), "{message} bad");
    }
    let repair = |message: &str, edit: &dyn Fn(&mut Value)| {
        let mut value = read(message, "bad");
        edit(&mut value);
        assert!(accepts(message, &value), "{message}: {value}");
    };
    repair("job-request", &|v| {
        v["deadline"] = json!("2027-01-01T12:00:00Z")
    });
    repair("receipt", &|v| v["state"] = json!("running"));
    repair("result", &|v| v["execution"] = json!("completed"));
    repair("outcome", &|v| {
        v["review"]["tip"] = json!("2222222222222222222222222222222222222222")
    });
}

#[test]
fn unknown_fields_are_accepted_and_unknown_versions_refused() {
    for (message, _) in SCHEMAS {
        let extra = changed(message, |v| v["x_later"] = json!({"a": 1}));
        assert!(accepts(message, &extra), "{message}");
        let later = changed(message, |v| v["version"] = json!(2));
        assert!(!accepts(message, &later), "{message}");
        let none = changed(message, |v| remove(v, "", "version"));
        assert!(!accepts(message, &none), "{message}");
    }
}

#[test]
fn job_request_rules() {
    let refused = |edit: &dyn Fn(&mut Value)| {
        let value = changed("job-request", edit);
        assert!(!accepts("job-request", &value), "{value}");
    };
    refused(&|v| v["zone"] = json!("secret"));
    refused(&|v| v["step"] = json!("land"));
    refused(&|v| v["wait"] = json!("whenever"));
    refused(&|v| v["deadline"] = json!("tomorrow"));
    refused(&|v| v["request_id"] = json!(""));
    refused(&|v| v["brief"]["sha256"] = json!("abc"));
    // A build has no tip yet; a review is of an exact one.
    refused(&|v| v["workspace"]["tip"] = json!("abc"));
    refused(&|v| v["step"] = json!("review"));

    let review = changed("job-request", |v| {
        v["step"] = json!("review");
        v["workspace"]["tip"] = json!("abc");
    });
    assert!(accepts("job-request", &review));
    let no_wait_for_quota = changed("job-request", |v| {
        v["wait"] = json!("now-any-tier");
        remove(v, "", "deadline");
    });
    assert!(accepts("job-request", &no_wait_for_quota));
}

#[test]
fn a_completed_result_says_what_ran() {
    for field in ["maker", "model", "session_id", "output", "usage"] {
        let value = changed("result", |v| remove(v, "", field));
        assert!(!accepts("result", &value), "{field}");
    }
    let no_offer = json!({
        "version": 1, "order_id": "o", "slice_id": "s", "request_id": "r", "job_id": "j",
        "execution": "no_offer", "failure_class": "none"
    });
    assert!(accepts("result", &no_offer));
    let quota = changed("result", |v| {
        v["execution"] = json!("failed");
        v["failure_class"] = json!("quota");
        v["retry_after"] = json!("2027-01-01T12:00:00Z");
    });
    assert!(accepts("result", &quota));
}

#[test]
fn an_outcome_has_a_landed_commit_or_the_reason_it_never_landed() {
    let neither = changed("outcome", |v| remove(v, "", "landed_commit"));
    assert!(!accepts("outcome", &neither));
    let both = changed("outcome", |v| v["not_landed_reason"] = json!("conflict"));
    assert!(!accepts("outcome", &both));
    let never = json!({
        "version": 1, "order_id": "o", "slice_id": "s", "request_id": "r",
        "not_landed_reason": "build failed"
    });
    assert!(accepts("outcome", &never));
    for field in ["verdict", "base", "tip"] {
        let value = changed("outcome", |v| remove(v, "/review", field));
        assert!(!accepts("outcome", &value), "{field}");
    }
}

#[test]
fn outcome_values_are_the_closed_sets_and_full_commit_ids() {
    let refused = |edit: &dyn Fn(&mut Value)| {
        let value = changed("outcome", edit);
        assert!(!accepts("outcome", &value), "{value}");
    };
    refused(&|v| v["review"]["verdict"] = json!("MAYBE"));
    refused(&|v| v["check"] = json!("yellow"));
    // No abbreviation and no ref name: each names one exact commit.
    refused(&|v| v["review"]["base"] = json!("1111111"));
    refused(&|v| v["review"]["tip"] = json!("main"));
    refused(&|v| v["landed_commit"] = json!("3333333"));
}

#[test]
fn a_landing_closes_its_slice_and_without_one_the_factory_says() {
    let landed = |closed: Value| changed("outcome", |v| v["slice_closed"] = closed.clone());
    assert!(accepts("outcome", &landed(json!(true))));
    assert!(!accepts("outcome", &landed(json!(false))));
    assert!(!accepts("outcome", &landed(json!("yes"))));
    // Without a landing both are true statements: given up, or still open.
    for closed in [true, false] {
        let never = changed("outcome", |v| {
            remove(v, "", "landed_commit");
            v["not_landed_reason"] = json!("superseded");
            v["slice_closed"] = json!(closed);
        });
        assert!(accepts("outcome", &never), "{closed}");
    }
}

#[test]
fn nothing_lands_beside_a_fix_review_or_a_red_check() {
    for (pointer, value) in [("/review/verdict", "FIX"), ("/check", "red")] {
        let landed = changed("outcome", |v| {
            *v.pointer_mut(pointer).unwrap() = json!(value)
        });
        assert!(!accepts("outcome", &landed), "{pointer}");
        let never = changed("outcome", |v| {
            *v.pointer_mut(pointer).unwrap() = json!(value);
            remove(v, "", "landed_commit");
            v["not_landed_reason"] = json!("refused");
        });
        assert!(accepts("outcome", &never), "{pointer}");
    }
}

#[test]
fn every_message_carries_the_three_ids() {
    for (message, _) in SCHEMAS {
        for id in ["order_id", "slice_id", "request_id"] {
            let without = changed(message, |v| remove(v, "", id));
            assert!(!accepts(message, &without), "{message} without {id}");
            let empty = changed(message, |v| v[id] = json!(""));
            assert!(!accepts(message, &empty), "{message} with an empty {id}");
        }
    }
}

#[test]
fn the_job_request_allows_exactly_the_zones_of_caiz() {
    let (_, schema) = SCHEMAS
        .iter()
        .find(|(name, _)| *name == "job-request")
        .unwrap();
    let schema: Value = serde_json::from_str(schema).unwrap();
    let zones: Vec<&str> = caiz::ALL.iter().map(|zone| zone.as_str()).collect();
    assert_eq!(schema["properties"]["zone"]["enum"], json!(zones));
}

#[test]
fn a_request_id_with_outer_blanks_is_refused_in_every_message() {
    for (message, _) in SCHEMAS {
        for id in ["", " ", " req-1", "req-1 ", "\treq-1", "req-1\n"] {
            let value = changed(message, |v| v["request_id"] = json!(id));
            assert!(!accepts(message, &value), "{message}: {id:?}");
        }
        for id in ["r", "req 1"] {
            let value = changed(message, |v| v["request_id"] = json!(id));
            assert!(accepts(message, &value), "{message}: {id:?}");
        }
    }
}

#[test]
fn a_price_limit_is_nothing_an_amount_in_dollars_or_any() {
    let with = |limit: Value| {
        accepts(
            "job-request",
            &changed("job-request", |v| v["price_limit"] = limit),
        )
    };
    for ok in [
        json!(null),
        json!("any"),
        json!({"amount": "0", "currency": "USD"}),
        json!({"amount": "12", "currency": "USD"}),
        json!({"amount": "0.05", "currency": "USD"}),
    ] {
        assert!(with(ok.clone()), "{ok}");
    }
    assert!(accepts(
        "job-request",
        &changed("job-request", |v| remove(v, "", "price_limit"))
    ));
    for bad in [
        json!("included"),
        json!("Any"),
        json!(2.5),
        json!({}),
        json!({"amount": "1"}),
        json!({"currency": "USD"}),
        json!({"amount": 1, "currency": "USD"}),
        json!({"amount": "-1", "currency": "USD"}),
        json!({"amount": "1e3", "currency": "USD"}),
        json!({"amount": ".5", "currency": "USD"}),
        json!({"amount": "1,5", "currency": "USD"}),
        json!({"amount": "", "currency": "USD"}),
        json!({"amount": "1", "currency": "EUR"}),
        json!({"amount": "1", "currency": "USD", "per": "day"}),
    ] {
        assert!(!with(bad.clone()), "{bad}");
    }
}

#[test]
fn reviews_is_optional_and_names_one_request() {
    let with = |reviews: Value| {
        accepts(
            "job-request",
            &changed("job-request", |v| v["reviews"] = reviews),
        )
    };
    assert!(with(json!("req-0000")));
    for bad in [json!(""), json!(" r"), json!(null), json!(["r"]), json!(1)] {
        assert!(!with(bad.clone()), "{bad}");
    }
}
