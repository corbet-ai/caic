//! The four messages between the factory and `cai`: one schema each, checked against one
//! accepted and one refused example (`schemas/work-contract/README.md`).

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result, bail};
use jsonschema::error::ValidationErrorKind;
use jsonschema::{ValidationError, Validator};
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

/// How much of a value a fault repeats, in characters.
const SHOWN: usize = 60;

/// What speaks against `value` as the message `name` (the names of [`SCHEMAS`]), one line per
/// fault: the field, then what is wrong with it. Empty when the message is valid.
pub fn faults(name: &str, value: &Value) -> Result<Vec<String>> {
    let (_, schema) = SCHEMAS
        .iter()
        .find(|(known, _)| *known == name)
        .with_context(|| format!("there is no message {name:?}"))?;
    let validator = validator(schema)?;
    let schema: Value = serde_json::from_str(schema).context("schema is not JSON")?;
    Ok(validator
        .iter_errors(value)
        .map(|error| {
            let field = error.instance_path().as_str().trim_start_matches('/');
            let what = fault(&schema, &error);
            if field.is_empty() {
                what
            } else {
                format!("{}: {what}", field.replace('/', "."))
            }
        })
        .collect())
}

fn fault(schema: &Value, error: &ValidationError<'_>) -> String {
    let shown = shown(error.instance());
    let plain = || error.masked_with(shown.as_str()).to_string();
    match error.kind() {
        // A pattern tells a person little. Where the schema says in words what belongs there,
        // those words answer.
        ValidationErrorKind::Pattern { .. } | ValidationErrorKind::Not { .. } => {
            match meaning(schema, error) {
                Some(words) => format!("{shown} does not fit. {words}"),
                None => plain(),
            }
        }
        ValidationErrorKind::AnyOf { context } => {
            let required = context.iter().map(|branch| match branch.as_slice() {
                [only] => match only.kind() {
                    ValidationErrorKind::Required { property } => property.as_str(),
                    _ => None,
                },
                _ => None,
            });
            if let Some(names) = required.collect::<Option<Vec<_>>>() {
                return format!("needs {}", names.join(" or "));
            }
            match meaning(schema, error) {
                Some(words) => format!("{shown} does not fit. {words}"),
                None => plain(),
            }
        }
        _ => plain(),
    }
}

/// What the schema says in words about the field a fault stands at.
fn meaning<'s>(schema: &'s Value, error: &ValidationError<'_>) -> Option<&'s str> {
    let (field, _keyword) = error.schema_path().as_str().rsplit_once('/')?;
    schema.pointer(field)?.get("description")?.as_str()
}

/// The value as it was written, cut short: a request can hold long text.
fn shown(value: &Value) -> String {
    let whole = value.to_string();
    match whole.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}...", &whole[..end]),
        None => whole,
    }
}

/// Two rules per pair of examples: every message has `<message>.good.json` and
/// `<message>.bad.json`, and may have more pairs named `<message>.<case>.…` for one point
/// of its schema. The good example is accepted. The bad one is a version 1 message one
/// field away from that accepted one, and refused: so the refusal is that field's.
pub(crate) fn check(dir: &Path) -> Result<Vec<RuleResult>> {
    // The plain pair is asked for even when both its files are missing.
    let mut pairs: BTreeSet<(usize, String)> = (0..SCHEMAS.len())
        .map(|at| (at, SCHEMAS[at].0.to_owned()))
        .collect();
    for name in entry_names(dir)? {
        let pair = name
            .strip_suffix(".good.json")
            .or_else(|| name.strip_suffix(".bad.json"))
            .and_then(|stem| {
                let message = stem.split_once('.').map_or(stem, |(message, _)| message);
                let at = SCHEMAS.iter().position(|(known, _)| *known == message)?;
                (!stem.ends_with('.')).then(|| (at, stem.to_owned()))
            });
        let Some(pair) = pair else {
            bail!("no rule covers {}", dir.join(&name).display());
        };
        pairs.insert(pair);
    }
    let mut results = Vec::new();
    for (at, pair) in pairs {
        let validator = validator(SCHEMAS[at].1)?;
        // A missing file or one that is not JSON passes neither rule.
        let good = read_json(&dir.join(format!("{pair}.good.json")))?
            .filter(|good| validator.is_valid(good));
        let bad = read_json(&dir.join(format!("{pair}.bad.json")))?;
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
                rule: format!("{DIR}/{pair}/{side}"),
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
