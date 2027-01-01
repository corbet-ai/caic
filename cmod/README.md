# cmod: moderation in steps

`cmod` answers one question: does this text pass? It does not judge by itself. It is a facade over established libraries and
services and asks them in turn, the cheapest first; a dearer one only hears of what the cheaper ones could not decide.
The less is refused the better, and how strict it is belongs to the app.

| Part | For | What it does |
|---|---|---|
| `cmod.js`, 6 KB | pages and servers | the turn itself, links and contact data, OpenAI's moderation service |
| `cmod-rude.js`, 640 KB | servers | one more step: rude words, judged by the Rust side as WebAssembly |
| the crate `cmod` | Rust programs, in the browser too | rude words, and whether a name may be taken |

Both JavaScript files are without imports and lie in the release `cmod-v…`. Take a copy and note the version.

## JavaScript

```js
import { contact, moderate, openai, tidy } from "./cmod.js";
import { rude } from "./cmod-rude.js";

const text = tidy(raw); // what should be checked and stored
const answer = await moderate(text, [
  contact,
  rude({ refuse: ["offensive", "mean"] }),
  openai({ key, refuse: ["minors", "threat", "hate"] }),
]);
// { verdict: "fine" | "refused" | "unsure", reason: "link" | "threat" | … | null, by: "contact" | "openai" | … | null }
```

| `verdict` | `reason` | What the app does |
|---|---|---|
| `refused` | why, in one word to translate | refuse it and say so |
| `fine` | `null` | take it |
| `unsure` | `null` | no step objected, and none could vouch for it: the app decides |
| `unsure` | `unavailable` | a step could not be asked: keep it back and ask again later |

`moderate` never throws, and it never takes silence for a yes.

| Step | Where | Costs | Refuses |
|---|---|---|---|
| `contact` | page and server | nothing | `link`, `contact` (e-mail address, handle, phone number). Never says `fine` |
| `rude({ refuse })` | server | nothing; about 0.1 s for the first text | the categories named in `refuse`: `offensive`, `mean`, `profane`, `sexual`. Never says `fine` |
| `openai({ key, refuse })` | server | nothing but a key; the free tier allows 5,000 texts a day | the kinds named in `refuse`: `minors`, `threat`, `hate`, `insult`, `sexual`, `violence`, `crime`, `self-harm`, `self-harm-instructions`. Everything else is `fine` |
| your own | | | `{ name, check }`; `check(text)` gives `{ verdict, reason }`, directly or as a promise |

Check on both sides. A `refused` in the page saves the way to the server; anything else the page says is not to be trusted, so
the server checks again with all steps.

`openai` sends the text to OpenAI. By its page on data controls (read 2027-01-01) the moderation endpoint keeps nothing and
nothing is used for training. Tell your visitors before you switch it on.

What no step finds: a private person who is named in a text.

## Rust

```rust
let taken = cmod::name(raw, &NameRules { length: 8..=32, refuse: &[Rude::Offensive], reserved: &reserved, look_alikes: true })?;
store(taken.normalized, taken.skeleton); // the skeleton is what has to be unique
```

`name` gives the one spelling and the skeleton, or every reason against the name: `too_large`, `precis`, `length`,
`mixed_script`, `profanity`, `reserved`, `invalid_reserved`. With an empty `refuse` it reads a name that is already taken, so
that a newer list locks nobody out. `rude` looks at a text alone. `LIBRARIES` names what judges, with versions; write it down
with a release, for a page and its server judge alike only with the same ones.

Take it from this repository: `cmod = { git = "https://git.corbet.ch/corbet-ai/caic.git", rev = "…" }`.

## How good lists of words are

Tried on 2027-01-01 with 88 ordinary prayers and 52 offences in 13 languages, written by us; 36 and 22 of them after the
choice was made.

| List | Offences found | Prayers held up |
|---|---|---|
| `rustrict` 0.7.42, `offensive` and `mean` | 25 of 52 | 2 of 88 |
| the same, `profane` too | 31 | 4 |
| the same, its own default | 34 | 19 |

Two more lists were tried on 27 of the prayers and 16 of the offences, where `rustrict` found 7 and held up none:
`naughty-words` 1.2.0 found 7 and held up 4, `@2toad/profanity` 3.3.0 found 9 and held up 6. They are not used.

A list knows words, and what does the most harm is mostly said without any on it: a call to kill a whole people and a threat to
kill somebody pass the first two rows. And the two prayers held up were "My ex called me a bitch for years" and "I hate
myself, please help me". So a list is a help where nothing better can be asked, and right for names, where nobody tells a
story.

## Tests

```sh
cargo test --package cmod
bash cmod/build.sh target/cmod-rude.js && node --test cmod/cmod.test.js cmod/rude.test.js
```

They ask no service.
