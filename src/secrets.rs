//! No file of a family may hold secret material. Every file is searched, also one that no
//! other rule covers, for well-known shapes of keys and tokens. A secret of no known shape
//! is not found.

use std::path::Path;

use anyhow::{Context, Result, bail};
use regex::bytes::RegexSet;

use crate::{RuleResult, entry_names, zones};

/// The shapes, each as its issuer writes it.
const SHAPES: [&str; 12] = [
    // private keys: PEM, OpenSSH, PGP and age
    r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----",
    r"AGE-SECRET-KEY-1[0-9A-Z]{50,}",
    // GitHub, GitLab, Slack, AWS, Google
    r"\b(?:gh[oprsu]|github_pat)_[0-9A-Za-z_]{36,}",
    r"\bglpat-[0-9A-Za-z_-]{20,}",
    r"\bxox[abeoprs]-[0-9A-Za-z-]{10,}",
    r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
    r"\bAIza[0-9A-Za-z_-]{35}",
    // API keys of the `sk-` form, Stripe live keys
    r"\bsk-[0-9A-Za-z_-]{20,}",
    r"\b[rs]k_live_[0-9A-Za-z]{20,}",
    // signed tokens (JWT), bearer headers, passwords inside an address
    r"\beyJ[0-9A-Za-z_-]{8,}\.eyJ[0-9A-Za-z_-]{8,}\.[0-9A-Za-z_-]{8,}",
    r"(?i)\bbearer [0-9A-Za-z._~+/-]{20,}",
    r#"[A-Za-z][A-Za-z0-9+.-]*://[^/\s:@"'<>{}$]+:[^/\s@"'<>{}$]+@"#,
];

/// What a path component of a secret shape is called in a report.
const HIDDEN: &str = "<secret-shaped name>";

/// For each entry of `dir`: one passing rule, or one failing rule per file that holds a
/// secret shape in its content or its name.
pub(crate) fn check(dir: &Path, names: &[String]) -> Result<Vec<RuleResult>> {
    let shapes = shapes()?;
    let mut results = Vec::new();
    for name in names {
        let letter = if name == zones::DIR { "caiz" } else { "cai" };
        let mut found = Vec::new();
        search(&shapes, &dir.join(name), &shown(&shapes, name), &mut found)?;
        let rule = |path: &str| format!("secrets/{path}");
        if found.is_empty() {
            results.push(RuleResult {
                letter,
                rule: rule(name),
                pass: true,
            });
        }
        results.extend(found.iter().map(|path| RuleResult {
            letter,
            rule: rule(path),
            pass: false,
        }));
    }
    Ok(results)
}

/// `text`, a rule name or an error message, with every path component and every other
/// part of a secret shape left out: nothing that is printed may repeat one.
pub(crate) fn redacted(text: &str) -> Result<String> {
    let shapes = shapes()?;
    let parts: Vec<String> = text.split('/').map(|part| shown(&shapes, part)).collect();
    let mut out = parts.join("/");
    // Some shapes hold a `/` themselves, as a password in an address does.
    for shape in SHAPES {
        let shape = regex::Regex::new(shape).context("the secret shapes do not compile")?;
        out = shape.replace_all(&out, HIDDEN).into_owned();
    }
    Ok(out)
}

fn shapes() -> Result<RegexSet> {
    RegexSet::new(SHAPES).context("the secret shapes do not compile")
}

/// `name` as a report may repeat it.
fn shown(shapes: &RegexSet, name: &str) -> String {
    if shapes.is_match(name.as_bytes()) {
        HIDDEN.to_owned()
    } else {
        name.to_owned()
    }
}

/// Collect what at and under `path` holds a shape, in its name (a directory too) or, for a
/// file, in its content, under the names to report.
fn search(shapes: &RegexSet, path: &Path, as_shown: &str, found: &mut Vec<String>) -> Result<()> {
    let context = || format!("cannot read {as_shown}");
    // A link could lead out of the family: it is neither followed nor passed.
    let kind = std::fs::symlink_metadata(path)
        .with_context(context)?
        .file_type();
    let named = as_shown.ends_with(HIDDEN);
    if kind.is_dir() {
        if named {
            found.push(as_shown.to_owned());
        }
        for name in entry_names(path)? {
            let below = format!("{as_shown}/{}", shown(shapes, &name));
            search(shapes, &path.join(&name), &below, found)?;
        }
        return Ok(());
    }
    if !kind.is_file() {
        bail!("no rule covers {as_shown}: not a plain file");
    }
    if named || shapes.is_match(&std::fs::read(path).with_context(context)?) {
        found.push(as_shown.to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples are put together here so that no line of this file has a secret's shape.
    fn samples() -> Vec<String> {
        let a = |n| "A".repeat(n);
        vec![
            ["-----BEGIN ", "PRIVATE KEY-----"].concat(),
            ["-----BEGIN OPENSSH ", "PRIVATE KEY-----"].concat(),
            ["AGE-SECRET-", "KEY-1", &a(58)].concat(),
            ["gh", "p_", &a(36)].concat(),
            ["gl", "pat-", &a(20)].concat(),
            ["xo", "xb-1234567890-abc"].concat(),
            ["AK", "IA", &a(16)].concat(),
            ["AI", "za", &a(35)].concat(),
            ["s", "k-ant-api03-", &a(30)].concat(),
            ["s", "k_live_", &a(24)].concat(),
            ["ey", "JhbGciOiJ9.ey", "JzdWIiOiJ9.c2lnbmF0dXJl"].concat(),
            ["Authorization: Bear", "er ", &a(24)].concat(),
            ["postgres://app:", "hunter2@db:5432/x"].concat(),
        ]
    }

    #[test]
    fn every_shape_is_found() {
        let shapes = RegexSet::new(SHAPES).unwrap();
        for sample in samples() {
            let line = format!("value = \"{sample}\"\n");
            assert!(shapes.is_match(line.as_bytes()), "{sample}");
        }
        for (idx, shape) in SHAPES.iter().enumerate() {
            let used = samples()
                .iter()
                .any(|s| shapes.matches(s.as_bytes()).matched(idx));
            assert!(used, "no sample for {shape}");
        }
    }

    #[test]
    fn references_and_commit_ids_are_not_secrets() {
        let shapes = RegexSet::new(SHAPES).unwrap();
        for text in [
            r#"token_env = "OPENAI_API_KEY""#,
            r#"holder = { sops_path = { path = "knowledge/secrets/forge.yml" } }"#,
            r#""tip": "2222222222222222222222222222222222222222""#,
            "https://git.corbet.ch/corbet-ai/caic.git",
            "https://user:${TOKEN}@host/path",
            "Authorization: Bearer <token>",
            "a task-or-disk-name-of-many-many-letters",
        ] {
            assert!(!shapes.is_match(text.as_bytes()), "{text}");
        }
    }
}
