//! `caic`: conformance checks of the `cai` family.
//!
//! A family directory holds example files; each rule reads some of them and passes or
//! fails. Checks are offline and fail closed: an entry no rule covers, a missing
//! example or a directory with nothing to check is never a pass. A report names rules
//! only and never repeats anything read from a file.

mod secrets;
pub mod work_contract;
pub mod zones;

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Serialize;

/// The outcome of one rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleResult {
    /// The letter the rule belongs to (`cai` for the bare family).
    pub letter: &'static str,
    pub rule: String,
    pub pass: bool,
}

/// The conformance report, `schemas/conformance-report.schema.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub ok: bool,
    pub checked: usize,
    pub failed: usize,
    pub results: Vec<RuleResult>,
}

impl Report {
    fn new(results: Vec<RuleResult>) -> Self {
        let failed = results.iter().filter(|r| !r.pass).count();
        Self {
            schema_version: 1,
            ok: failed == 0,
            checked: results.len(),
            failed,
            results,
        }
    }
}

/// Run every rule over `dir`, or only the rules of `letter`.
///
/// An error means the check could not be made (no such directory, an unreadable file, an
/// entry no rule covers, nothing to check), which is not the same as a failed rule. Every
/// file is searched for secrets first; a failure among them that the report keeps stands
/// even when the other rules cannot be judged. No name of a secret shape is repeated,
/// neither in a rule nor in an error.
pub fn check_family_dir(dir: &Path, letter: Option<&str>) -> Result<Report> {
    match judge(dir, letter) {
        Ok(mut results) => {
            for result in &mut results {
                result.rule = secrets::redacted(&result.rule)?;
            }
            Ok(Report::new(results))
        }
        Err(err) => bail!("{}", secrets::redacted(&format!("{err:#}"))?),
    }
}

fn judge(dir: &Path, letter: Option<&str>) -> Result<Vec<RuleResult>> {
    let names = entry_names(dir)?;
    let mut results = secrets::check(dir, &names)?;
    let unjudged = match check_entries(dir, &names) {
        Ok(rules) => {
            results.extend(rules);
            None
        }
        Err(err) => Some(err),
    };
    if let Some(letter) = letter {
        results.retain(|r| r.letter == letter);
    }
    // Only a failure that is still in the report may stand for rules that did not run.
    if let Some(err) = unjudged
        && results.iter().all(|r| r.pass)
    {
        return Err(err);
    }
    if results.is_empty() {
        bail!("nothing to check in {}", dir.display());
    }
    Ok(results)
}

/// The rules of each covered entry.
fn check_entries(dir: &Path, names: &[String]) -> Result<Vec<RuleResult>> {
    let mut results = Vec::new();
    for name in names {
        match name.as_str() {
            work_contract::DIR => results.extend(work_contract::check(&dir.join(name))?),
            zones::DIR => results.extend(zones::check(&dir.join(name))?),
            _ => bail!("no rule covers {}", dir.join(name).display()),
        }
    }
    Ok(results)
}

/// The names in `dir`, sorted.
pub(crate) fn entry_names(dir: &Path) -> Result<Vec<String>> {
    let context = || format!("cannot read directory {}", dir.display());
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(context)? {
        let name = entry.with_context(context)?.file_name();
        names.push(name.to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}
