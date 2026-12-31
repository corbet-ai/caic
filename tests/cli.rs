use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use caic::work_contract::{SCHEMAS, validator};
use serde_json::Value;

const REPORT_SCHEMA: &str = include_str!("../schemas/conformance-report.schema.json");

fn caic(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_caic"))
        .args(args)
        .output()
        .expect("caic runs")
}

fn check(dir: &Path) -> Output {
    caic(&["check", "--family-dir", dir.to_str().unwrap(), "--json"])
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

/// How many examples of messages there are.
fn examples() -> usize {
    let folder = fixtures().join("work-contract");
    std::fs::read_dir(folder).unwrap().count()
}

/// A writable copy of the repository's family directory.
fn copy_of_fixtures() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let contract = dir.path().join("work-contract");
    for area in ["work-contract", "zones"] {
        let to = dir.path().join(area);
        std::fs::create_dir(&to).unwrap();
        for entry in std::fs::read_dir(fixtures().join(area)).unwrap() {
            let entry = entry.unwrap();
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    (dir, contract)
}

fn report(out: &Output) -> Value {
    let report: Value = serde_json::from_slice(&out.stdout).expect("report is JSON");
    assert!(
        validator(REPORT_SCHEMA).unwrap().is_valid(&report),
        "{report}"
    );
    report
}

fn failed_rules(out: &Output) -> Vec<String> {
    report(out)["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["pass"] == false)
        .map(|r| {
            format!(
                "{} {}",
                r["letter"].as_str().unwrap(),
                r["rule"].as_str().unwrap()
            )
        })
        .collect()
}

/// A token of a known shape, put together so that this file does not hold one.
fn token() -> String {
    ["gh", "p_", &"B".repeat(36)].concat()
}

#[test]
fn a_secret_in_any_file_fails_and_is_not_repeated() {
    let (dir, contract) = copy_of_fixtures();
    let zone = dir.path().join("zones").join("private.toml");
    let text = std::fs::read_to_string(&zone).unwrap();
    std::fs::write(&zone, format!("{text}# {}\n", token())).unwrap();
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(failed_rules(&out), ["caiz secrets/zones/private.toml"]);

    // A file no rule covers, deep down, with the token also as its name.
    std::fs::create_dir(contract.join("old")).unwrap();
    std::fs::write(contract.join("old").join(token()), "nothing").unwrap();
    std::fs::write(dir.path().join("notes"), token()).unwrap();
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        failed_rules(&out),
        [
            "cai secrets/notes",
            "cai secrets/work-contract/old/<secret-shaped name>",
            "caiz secrets/zones/private.toml",
        ]
    );
    for stream in [&out.stdout, &out.stderr] {
        assert!(!String::from_utf8_lossy(stream).contains(&token()));
    }
}

#[test]
fn with_a_letter_its_own_files_are_still_searched() {
    for (letter, area, file, rule) in [
        (
            "caiz",
            "zones",
            "private.toml",
            "caiz secrets/zones/private.toml",
        ),
        (
            "cai",
            "work-contract",
            "receipt.good.json",
            "cai secrets/work-contract/receipt.good.json",
        ),
    ] {
        let (dir, _) = copy_of_fixtures();
        let path = dir.path().join(area).join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}\n# {}\n", token())).unwrap();
        let family = dir.path().to_str().unwrap();
        let out = caic(&[
            "check",
            "--family-dir",
            family,
            "--letter",
            letter,
            "--json",
        ]);
        assert_eq!(out.status.code(), Some(1), "{letter}: {out:?}");
        assert!(failed_rules(&out).contains(&rule.to_owned()), "{out:?}");
    }
}

#[test]
fn a_secret_the_letter_filters_out_does_not_excuse_rules_that_did_not_run() {
    let (dir, _) = copy_of_fixtures();
    std::fs::write(dir.path().join("notes"), token()).unwrap();
    std::fs::write(dir.path().join("zones").join("public.toml"), "garbage [").unwrap();
    std::fs::write(dir.path().join("zones").join("readme"), "no rule").unwrap();
    let family = dir.path().to_str().unwrap();
    let only = |letter| {
        caic(&[
            "check",
            "--family-dir",
            family,
            "--letter",
            letter,
            "--json",
        ])
    };
    let out = only("caiz");
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    // The finding is kept by its own letter, so it stands.
    let out = only("cai");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(failed_rules(&out), ["cai secrets/notes"]);
}

#[test]
fn a_name_of_a_secret_shape_is_a_finding_and_is_printed_nowhere() {
    // Directories, empty or holding a clean file, and a zone file named like a token.
    for (at, file) in [
        ("", None),
        ("work-contract", None),
        ("", Some("clean")),
        ("work-contract", Some("clean")),
        ("zones", Some("")),
    ] {
        let (dir, _) = copy_of_fixtures();
        let parent = dir.path().join(at);
        match file {
            Some("") => {
                std::fs::write(parent.join(format!("{}.toml", token())), "label = 1").unwrap();
            }
            file => {
                std::fs::create_dir(parent.join(token())).unwrap();
                if let Some(file) = file {
                    std::fs::write(parent.join(token()).join(file), "nothing").unwrap();
                }
            }
        }
        let family = dir.path().to_str().unwrap();
        for args in [&["--json"][..], &[], &["--letter=cai"], &["--letter=caiz"]] {
            let mut all = vec!["check", "--family-dir", family];
            all.extend(args);
            let out = caic(&all);
            for stream in [&out.stdout, &out.stderr] {
                let printed = String::from_utf8_lossy(stream);
                assert!(!printed.contains(&token()), "{at} {file:?}: {printed}");
            }
            if args == ["--json"] {
                assert_eq!(out.status.code(), Some(1), "{at} {file:?}: {out:?}");
                assert!(!failed_rules(&out).is_empty());
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn a_link_is_neither_followed_nor_passed() {
    let (dir, _) = copy_of_fixtures();
    let link = dir.path().join("zones").join("public.toml");
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(fixtures().join("zones").join("public.toml"), &link).unwrap();
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("not a plain file"), "{err}");
}

#[test]
fn version_names_the_crate_version() {
    let out = caic(&["--version"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        format!("caic {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn repository_fixtures_pass_every_rule() {
    let out = check(&fixtures());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report = report(&out);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["ok"], true);
    // No example is passed over; besides them three zones and two secret rules.
    assert_eq!(report["checked"], examples() + 3 + 2);
    assert_eq!(report["failed"], 0);
}

#[test]
fn refused_good_example_is_named_and_its_content_is_not_echoed() {
    let (dir, contract) = copy_of_fixtures();
    std::fs::write(
        contract.join("receipt.good.json"),
        r#"{"version":1,"request_id":"r","job_id":"j","state":"sk-live-DO-NOT-PRINT"}"#,
    )
    .unwrap();
    for args in [&["--json"][..], &[]] {
        let mut all = vec!["check", "--family-dir", dir.path().to_str().unwrap()];
        all.extend(args);
        let out = caic(&all);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        for stream in [&out.stdout, &out.stderr] {
            assert!(!String::from_utf8_lossy(stream).contains("DO-NOT-PRINT"));
        }
    }
    // The bad example cannot be judged without an accepted good one.
    assert_eq!(
        failed_rules(&check(dir.path())),
        [
            "cai work-contract/receipt/good",
            "cai work-contract/receipt/bad",
        ]
    );
}

#[test]
fn accepted_bad_missing_and_unparsable_examples_fail_their_rule() {
    let (dir, contract) = copy_of_fixtures();
    std::fs::copy(
        contract.join("result.good.json"),
        contract.join("result.bad.json"),
    )
    .unwrap();
    std::fs::remove_file(contract.join("outcome.good.json")).unwrap();
    std::fs::write(contract.join("receipt.bad.json"), "not json").unwrap();
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        failed_rules(&out),
        [
            "cai work-contract/receipt/bad",
            "cai work-contract/result/bad",
            "cai work-contract/outcome/good",
            "cai work-contract/outcome/bad",
        ]
    );
}

#[test]
fn what_cannot_be_checked_is_never_a_pass() {
    let exit_2 = |out: Output| {
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
    };
    let empty = tempfile::tempdir().unwrap();
    exit_2(check(empty.path()));
    exit_2(check(&empty.path().join("absent")));

    let (dir, contract) = copy_of_fixtures();
    std::fs::write(contract.join("reciept.good.json"), "{}").unwrap();
    exit_2(check(dir.path()));

    let (dir, _) = copy_of_fixtures();
    std::fs::create_dir(dir.path().join("vendors")).unwrap();
    exit_2(check(dir.path()));

    let (dir, _) = copy_of_fixtures();
    std::fs::write(dir.path().join("zones/README.md"), "").unwrap();
    exit_2(check(dir.path()));

    let (dir, _) = copy_of_fixtures();
    for zone in ["public", "private", "confidential"] {
        std::fs::remove_file(dir.path().join(format!("zones/{zone}.toml"))).unwrap();
    }
    exit_2(check(dir.path()));

    exit_2(caic(&["check"]));
    exit_2(caic(&["check", "--family-dir"]));
    exit_2(caic(&["check", "--nope"]));
    exit_2(caic(&[]));
}

#[test]
fn a_named_pair_of_examples_needs_both_and_a_message_it_belongs_to() {
    let (dir, contract) = copy_of_fixtures();
    std::fs::remove_file(contract.join("outcome.slice-closed.bad.json")).unwrap();
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        failed_rules(&out),
        ["cai work-contract/outcome.slice-closed/bad"]
    );
    for stray in ["answer.good.json", "outcome..good.json", "outcome.json"] {
        let (dir, contract) = copy_of_fixtures();
        std::fs::write(contract.join(stray), "{}").unwrap();
        let out = check(dir.path());
        assert_eq!(out.status.code(), Some(2), "{stray}: {out:?}");
    }
}

#[test]
fn letter_selects_rules_and_an_unknown_letter_checks_nothing() {
    let dir = fixtures();
    let dir = dir.to_str().unwrap();
    let out = caic(&["check", "--family-dir", dir, "--letter", "cai", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(report(&out)["checked"], examples() + 1);
    let out = caic(&["check", "--family-dir", dir, "--letter=caiz", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(report(&out)["checked"], 4);
    let out = caic(&["check", "--family-dir", dir, "--letter=caiv", "--json"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

#[test]
fn report_schema_accepts_its_good_example_and_refuses_its_bad_one() {
    let validator = validator(REPORT_SCHEMA).unwrap();
    let read = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    assert!(validator.is_valid(&read(include_str!("data/conformance-report.valid.json"))));
    assert!(!validator.is_valid(&read(include_str!("data/conformance-report.invalid.json"))));
}

#[test]
fn a_bad_example_refused_for_more_than_its_one_point_fails_its_rule() {
    let fixture =
        |name: &str| std::fs::read_to_string(fixtures().join("work-contract").join(name)).unwrap();
    let good = |message: &str| fixture(&format!("{message}.good.json"));
    let version_2 = |message: &str| good(message).replacen("\"version\": 1", "\"version\": 2", 1);
    let receipt = good("receipt");
    let two_changes = receipt
        .replacen("\"queued\"", "\"done\"", 1)
        .replacen("job-0001", "job-0002", 1);
    for (message, bad) in [
        ("receipt", "{}".to_owned()),
        ("receipt", "null".to_owned()),
        ("receipt", version_2("receipt")),
        ("receipt", two_changes),
        ("receipt", receipt.clone()),
        ("job-request", "{}".to_owned()),
        ("result", receipt.clone()),
        // Refused for one reason only (no commit and no reason), yet another message.
        ("outcome", receipt.clone()),
    ] {
        let (dir, contract) = copy_of_fixtures();
        std::fs::write(contract.join(format!("{message}.bad.json")), &bad).unwrap();
        let out = check(dir.path());
        assert_eq!(out.status.code(), Some(1), "{message}: {bad}");
        assert_eq!(
            failed_rules(&out),
            [format!("cai work-contract/{message}/bad")],
            "{bad}"
        );
    }
}

#[test]
fn a_repeated_flag_is_a_usage_error() {
    let dir = fixtures();
    let dir = dir.to_str().unwrap();
    let inline = format!("--family-dir={dir}");
    for args in [
        &["--family-dir", "/nonexistent", "--family-dir", dir][..],
        &["--family-dir", dir, "--family-dir", "/nonexistent"],
        &[&inline, "--family-dir", dir],
        &["--family-dir", dir, "--letter", "caiz", "--letter", "cai"],
        &["--family-dir", dir, "--json", "--json"],
    ] {
        let out = caic(&[&["check"], args].concat());
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
    }
}

/// A family directory that holds one zone file.
fn zone_family(file: &str, text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("zones")).unwrap();
    std::fs::write(dir.path().join("zones").join(file), text).unwrap();
    dir
}

#[test]
fn a_zone_file_declares_the_zone_it_is_named_after() {
    for (file, text) in [
        ("public.toml", include_str!("data/zone-decl.valid.toml")),
        // The id may be left out: the file name says it.
        ("private.toml", "label = \"Private\"\nwhy = \"w\"\n"),
    ] {
        let dir = zone_family(file, text);
        let out = check(dir.path());
        assert_eq!(out.status.code(), Some(0), "{text}: {out:?}");
        assert_eq!(report(&out)["results"][0]["letter"], "caiz");
    }
}

#[test]
fn a_wrong_zone_file_fails_its_rule_without_echoing_it() {
    let secret = "sk-live-DO-NOT-PRINT";
    for (file, text) in [
        (
            "internal.toml",
            include_str!("data/zone-decl.invalid.toml").to_owned(),
        ),
        ("internal.toml", "label = \"l\"\nwhy = \"w\"\n".to_owned()),
        (
            "invalid.toml",
            "id = \"invalid\"\nlabel = \"\"\nwhy = \"\"\n".to_owned(),
        ),
        (
            "public.toml",
            "id = \"private\"\nlabel = \"l\"\nwhy = \"w\"\n".to_owned(),
        ),
        ("public.toml", "label = \" \"\nwhy = \"w\"\n".to_owned()),
        ("public.toml", "label = \"l\"\nwhy = \"\"\n".to_owned()),
        ("public.toml", "label = \"l\"\n".to_owned()),
        (
            "public.toml",
            format!("label = \"l\"\nwhy = \"w\"\ntoken = \"{secret}\"\n"),
        ),
        (
            "public.toml",
            format!("id = \"{secret}\"\nlabel = \"l\"\nwhy = \"w\"\n"),
        ),
        ("public.toml", secret.to_string()),
    ] {
        let dir = zone_family(file, &text);
        let out = check(dir.path());
        assert_eq!(out.status.code(), Some(1), "{file}: {text}: {out:?}");
        let stem = file.strip_suffix(".toml").unwrap();
        assert_eq!(failed_rules(&out), [format!("caiz zones/{stem}")], "{text}");
        for stream in [&out.stdout, &out.stderr] {
            assert!(!String::from_utf8_lossy(stream).contains(secret), "{text}");
        }
    }
}

/// The good example `name` with the value at `pointer` replaced.
fn example_with(name: &str, pointer: &str, value: Value) -> Value {
    let path = fixtures().join("work-contract").join(name);
    let mut example: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    *example.pointer_mut(pointer).unwrap() = value;
    example
}

#[test]
fn an_input_path_has_one_spelling_and_stays_below_the_directory_of_the_brief() {
    let request = validator(SCHEMAS[0].1).unwrap();
    for (path, accepted) in [
        ("reference.png", true),
        ("inputs/a..b/reference.png", true),
        ("..reference.png", true),
        (".hidden/a b/\u{fc}ber.png", true),
        (".", false),
        ("./reference.png", false),
        ("inputs/./reference.png", false),
        ("inputs//reference.png", false),
        ("inputs/", false),
        ("reference.png\n", false),
        ("inputs/refer\nence.png", false),
        ("", false),
        ("..", false),
        ("../reference.png", false),
        ("inputs/../../reference.png", false),
        ("inputs/..", false),
        ("/reference.png", false),
        ("\\\\host\\reference.png", false),
        ("inputs\\..\\reference.png", false),
    ] {
        let example = example_with(
            "job-request.inputs.good.json",
            "/inputs/0/path",
            path.into(),
        );
        assert_eq!(request.is_valid(&example), accepted, "{path:?}");
    }
}

#[test]
fn a_recording_may_come_with_its_language() {
    let request = validator(SCHEMAS[0].1).unwrap();
    for (language, accepted) in [
        ("de", true),
        ("de-CH", true),
        ("German", false),
        ("", false),
    ] {
        let input = serde_json::json!({
            "path": "talk.mp3",
            "sha256": "0".repeat(64),
            "media_type": "audio/mpeg",
            "role": "input",
            "language": language,
        });
        let example = example_with("job-request.inputs.good.json", "/inputs/0", input);
        assert_eq!(request.is_valid(&example), accepted, "{language:?}");
    }
}

#[test]
fn a_cost_is_an_amount_with_its_currency_or_null() {
    let result = validator(SCHEMAS[2].1).unwrap();
    for (cost, accepted) in [
        (Value::Null, true),
        (serde_json::json!({"amount": "0", "currency": "USD"}), true),
        (
            serde_json::json!({"amount": "1.20", "currency": "EUR"}),
            true,
        ),
        (serde_json::json!({"amount": "1.20"}), false),
        (
            serde_json::json!({"amount": "-1", "currency": "USD"}),
            false,
        ),
        (
            serde_json::json!({"amount": null, "currency": "USD"}),
            false,
        ),
        (serde_json::json!("0"), false),
        (serde_json::json!(0), false),
    ] {
        let example = example_with("result.cost.good.json", "/usage/cost", cost.clone());
        assert_eq!(result.is_valid(&example), accepted, "{cost}");
    }
}

#[test]
fn url_password_and_slash_bearer_are_redacted_in_errors() {
    let url = ["postgres://app:", "hunter2@db"].concat();
    let out = caic(&["check", "--family-dir", &url]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("hunter2"), "{err}");
    assert!(err.contains("<secret-shaped name>"), "{err}");

    let bearer = ["Bear", "er aaaaaaaaaa/bbbbbbbbbb"].concat();
    let out = caic(&["check", "--family-dir", &bearer]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("aaaaaaaaaa/bbbbbbbbbb"), "{err}");
    assert!(err.contains("<secret-shaped name>"), "{err}");
}
