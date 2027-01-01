# caic: Conformance

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

Conformance checks of the `cai` family: offline rules over example files.

Rules exist for three things: secret material in any file, the
[work contract](schemas/work-contract/README.md) between the factory and `cai`
(draft, version 1), and the zone declarations of
[`caiz`](https://git.corbet.ch/corbet-ai/caiz). Checks of the other letters'
files are not built yet.

[`cnsr/`](cnsr/README.md) asks the same of texts that strangers write: does this pass? It works in
steps, in JavaScript and as a Rust crate, and has nothing to do with the command below.

## Command

```sh
caic --version
caic check --family-dir DIR [--letter L] [--json]
```

`DIR` may hold these two entries; anything else in it is not covered.

`DIR/work-contract/` holds `<message>.good.json` and `<message>.bad.json` for the
messages `job-request`, `receipt`, `result` and `outcome`. A good example must be
accepted by its schema. A bad one must be refused, carry the same `version`, and
differ from the accepted good one in exactly one field, so that the refusal is
that field's. A message may have further pairs, `<message>.<case>.good.json` and
`.bad.json`, judged the same way (`outcome.slice-closed`).

`DIR/zones/` holds one `<zone>.toml` per declared zone, one rule each: `caiz`
reads it, it declares the zone it is named after (`public`, `private`,
`confidential`), with optional `id`, a `label` and a `why` that are not blank,
and no other field. Not every zone has to be declared.

Every file under `DIR` is searched first, also one no other rule covers, for
private keys, the token forms of GitHub, GitLab, Slack, AWS, Google, Stripe and
`sk-` API keys, signed tokens, bearer headers and passwords inside an address.
A secret of another shape is not found. An entry of `DIR` passes as one rule
`secrets/<entry>`; each matching path fails as `secrets/<path>`. A
name of a shape, of a file or a directory, is a finding itself and is printed
nowhere, neither in a rule nor in an error. A symbolic link is neither followed
nor passed. Text in UTF-16, compressed or otherwise encoded is not searched.

This repository's own set is `fixtures/`:

```sh
caic check --family-dir fixtures --json
```

| Exit | Meaning |
|---|---|
| `0` | every rule passed |
| `1` | a rule failed |
| `2` | no verdict: usage or IO error (a repeated flag included), an entry no rule covers, or nothing to check; a reported secret beside it is still exit `1` |

`--json` prints the report of `schemas/conformance-report.schema.json`
(`schema_version`, `ok`, `checked`, `failed`, `results` of `letter`, `rule`,
`pass`). A report and an error message name files and rules, never what a file
contains. `--letter` keeps the rules of one letter: `caiz` for the zones; the
work contract counts as `cai`, and so does a secret outside `zones/`. The secret
findings are narrowed the same way: every file is searched, only that letter's
results are kept, and a pass with `--letter` says nothing about the others' files.

The schemas are built into the program. It reads the files it is given and
nothing else, and needs no network.

## Build and checks

```sh
cargo fmt --all -- --check
cargo test --locked --workspace --all-targets
cargo clippy --workspace --all-targets --locked -- -D warnings
bash cnsr/build.sh target/cnsr-rude.js && node --test cnsr/cnsr.test.js cnsr/rude.test.js
```

CI is declared in `.ci/ccid.toml` and rendered to `.forgejo/workflows/`. The
release declared in `.ci/release.toml` is one static x86_64 Linux (musl)
executable, cut on demand; none has been released.

## Licences

`LGPL-3.0-only WITH LGPL-3.0-linking-exception`. See [LICENSE](LICENSE). The folder `cnsr/` is not
covered by it: `cnsr` is closed (`UNLICENSED`).
