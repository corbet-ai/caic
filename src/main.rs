use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "Usage:\n  caic --version\n  caic check --family-dir DIR [--letter L] [--json]";

struct CheckArgs {
    family_dir: PathBuf,
    letter: Option<String>,
    json: bool,
}

fn parse_check_args(mut args: impl Iterator<Item = String>) -> Result<CheckArgs, String> {
    let mut family_dir = None;
    let mut letter = None;
    let mut json = false;
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(v.to_owned())),
            None => (arg.as_str(), None),
        };
        let mut value = || {
            inline
                .clone()
                .or_else(|| args.next())
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("{flag} requires a value"))
        };
        // A repeated flag would silently drop what the first one named.
        let repeated = match flag {
            "--family-dir" => family_dir.replace(PathBuf::from(value()?)).is_some(),
            "--letter" => letter.replace(value()?).is_some(),
            "--json" if inline.is_none() => std::mem::replace(&mut json, true),
            other => return Err(format!("unknown argument: {other}")),
        };
        if repeated {
            return Err(format!("{flag} is given more than once"));
        }
    }
    Ok(CheckArgs {
        family_dir: family_dir.ok_or("--family-dir is required")?,
        letter,
        json,
    })
}

/// Exit 0: every rule passes. 1: a rule fails. 2: usage or IO, no verdict.
fn run_check(args: CheckArgs) -> anyhow::Result<ExitCode> {
    let report = caic::check_family_dir(&args.family_dir, args.letter.as_deref())?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        for r in &report.results {
            let mark = if r.pass { "pass" } else { "FAIL" };
            println!("{mark}  {}  {}", r.letter, r.rule);
        }
        println!("checked {}, failed {}", report.checked, report.failed);
    }
    Ok(ExitCode::from(u8::from(!report.ok)))
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let parsed = match args.next().as_deref() {
        Some("--version") if args.next().is_none() => {
            println!("caic {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("check") => parse_check_args(args),
        _ => Err("expected --version or check".to_owned()),
    };
    match parsed {
        Ok(parsed) => run_check(parsed).unwrap_or_else(|err| {
            eprintln!("caic: {err:#}");
            ExitCode::from(2)
        }),
        Err(msg) => {
            eprintln!("caic: {msg}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
