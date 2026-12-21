# caic: Conformance

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

Conformance checks of the `cai` family: offline rules over example files.

Today one set of rules exists, the [work contract](schemas/work-contract/README.md)
between the factory and `cai` (draft, version 1). Checks of the other letters'
files are not built yet.

## Command

```sh
caic --version
caic check --family-dir DIR [--letter L] [--json]
```

`DIR/work-contract/` holds `<message>.good.json` and `<message>.bad.json` for the
messages `job-request`, `receipt`, `result` and `outcome`. A good example must be
accepted by its schema. A bad one must be refused, carry the same `version`, and
differ from the accepted good one in exactly one field, so that the refusal is
that field's. This repository's own set is `fixtures/`:

```sh
caic check --family-dir fixtures --json
```

| Exit | Meaning |
|---|---|
| `0` | every rule passed |
| `1` | a rule failed |
| `2` | no verdict: usage or IO error (a repeated flag included), an entry no rule covers, or nothing to check |

`--json` prints the report of `schemas/conformance-report.schema.json`
(`schema_version`, `ok`, `checked`, `failed`, `results` of `letter`, `rule`,
`pass`). A report and an error message name files and rules, never what a file
contains. `--letter` keeps the rules of one letter; the work contract counts as
`cai`.

The schemas are built into the program. It reads the files it is given and
nothing else, and needs no network.

## Build and checks

```sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --all-targets --locked -- -D warnings
```

CI is declared in `.ci/ccid.toml` and rendered to `.forgejo/workflows/`. The
release declared in `.ci/release.toml` is one static x86_64 Linux (musl)
executable, cut on demand; none has been released.

## Licences

`LGPL-3.0-only WITH LGPL-3.0-linking-exception`. See [LICENSE](LICENSE).
