//! `zones/<zone>.toml`: one declaration per file, read and judged by `caiz`, the letter that
//! owns the zones, so that no second copy of the names or their rules exists here.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use caiz::{ZoneDecl, validate_zones};

use crate::{RuleResult, entry_names};

/// Where the declarations lie inside a family directory.
pub const DIR: &str = "zones";

/// One rule per file: it declares the zone it is named after, completely.
pub(crate) fn check(dir: &Path) -> Result<Vec<RuleResult>> {
    let mut results = Vec::new();
    for name in entry_names(dir)? {
        let path = dir.join(&name);
        let Some(stem) = name.strip_suffix(".toml") else {
            bail!("no rule covers {}", path.display());
        };
        let bytes =
            std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
        results.push(RuleResult {
            letter: "caiz",
            rule: format!("{DIR}/{stem}"),
            pass: declares(stem, &bytes),
        });
    }
    if results.is_empty() {
        bail!("no declaration in {}", dir.display());
    }
    Ok(results)
}

fn declares(stem: &str, bytes: &[u8]) -> bool {
    let Some(mut decl) = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| toml::from_str::<ZoneDecl>(text).ok())
    else {
        return false;
    };
    // As `caiz::load_zones` does: a file that writes no id declares its own name.
    if decl.id.is_empty() {
        decl.id = stem.to_owned();
    }
    validate_zones(&BTreeMap::from([(stem.to_owned(), decl)])).is_ok()
}
