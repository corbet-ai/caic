//! The four messages between the factory and `cai`: one schema each, checked against one
//! accepted and one refused example (`schemas/work-contract/README.md`).

use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result, bail};
use jsonschema::Validator;
use serde_json::Value;

use crate::{RuleResult, entry_names};

/// Where the examples lie inside a family directory.
pub const DIR: &str = "work-contract";

/// `(message, schema)`, in the order the messages are sent.
pub const SCHEMAS: [(&str, &str); 4] = [
    (
        "job-request",
        include_str!("../schemas/work-contract/job-request.schema.json"),
    ),
    (
        "receipt",
        include_str!("../schemas/work-contract/receipt.schema.json"),
    ),
    (
        "result",
        include_str!("../schemas/work-contract/result.schema.json"),
    ),
    (
        "outcome",
        include_str!("../schemas/work-contract/outcome.schema.json"),
    ),
];

/// Compile one schema, with `format` asserted and not only annotated.
pub fn validator(schema: &str) -> Result<Validator> {
    let schema: Value = serde_json::from_str(schema).context("schema is not JSON")?;
    jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)
        .map_err(|err| anyhow::anyhow!("schema does not compile: {err}"))
}

/// Two rules per message. The good example is accepted. The bad one is a version 1 message
/// one field away from that accepted one, and refused: so the refusal is that field's.
pub(crate) fn check(dir: &Path) -> Result<Vec<RuleResult>> {
    for name in entry_names(dir)? {
        let known = SCHEMAS.iter().any(|(message, _)| {
            name == format!("{message}.good.json") || name == format!("{message}.bad.json")
        });
        if !known {
            bail!("no rule covers {}", dir.join(&name).display());
        }
    }
    let mut results = Vec::new();
    for (message, schema) in SCHEMAS {
        let validator = validator(schema)?;
        // A missing file or one that is not JSON passes neither rule.
        let good = read_json(&dir.join(format!("{message}.good.json")))?
            .filter(|good| validator.is_valid(good));
        let bad = read_json(&dir.join(format!("{message}.bad.json")))?;
        let refused = match (&good, &bad) {
            (Some(good), Some(bad)) => {
                bad.get("version") == good.get("version")
                    && differences(good, bad) == 1
                    && !validator.is_valid(bad)
            }
            _ => false,
        };
        for (side, pass) in [("good", good.is_some()), ("bad", refused)] {
            results.push(RuleResult {
                letter: "cai",
                rule: format!("{DIR}/{message}/{side}"),
                pass,
            });
        }
    }
    Ok(results)
}

/// How many fields differ: one for a field only one side has and one for each value that
/// differs, looked for inside objects and arrays of equal length.
fn differences(a: &Value, b: &Value) -> usize {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            let of_a: usize = a
                .iter()
                .map(|(name, v)| b.get(name).map_or(1, |w| differences(v, w)))
                .sum();
            of_a + b.keys().filter(|name| !a.contains_key(*name)).count()
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            a.iter().zip(b).map(|(v, w)| differences(v, w)).sum()
        }
        _ => usize::from(a != b),
    }
}

/// `None` when the file does not exist or is not JSON.
fn read_json(path: &Path) -> Result<Option<Value>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).ok()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err).with_context(|| format!("cannot read {}", path.display())),
    }
}
