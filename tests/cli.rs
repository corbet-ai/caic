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

/// A writable copy of the repository's family directory.
fn copy_of_fixtures() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let contract = dir.path().join("work-contract");
    std::fs::create_dir(&contract).unwrap();
    for entry in std::fs::read_dir(fixtures().join("work-contract")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), contract.join(entry.file_name())).unwrap();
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
    assert_eq!(report["checked"], 2 * SCHEMAS.len());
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
    std::fs::create_dir(dir.path().join("zones")).unwrap();
    exit_2(check(dir.path()));

    exit_2(caic(&["check"]));
    exit_2(caic(&["check", "--family-dir"]));
    exit_2(caic(&["check", "--nope"]));
    exit_2(caic(&[]));
}

#[test]
fn letter_selects_rules_and_an_unknown_letter_checks_nothing() {
    let dir = fixtures();
    let dir = dir.to_str().unwrap();
    let out = caic(&["check", "--family-dir", dir, "--letter", "cai", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let out = caic(&["check", "--family-dir", dir, "--letter=caiz", "--json"]);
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
