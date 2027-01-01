# cnsr: what does not pass, in steps

`cnsr` answers one question: does this text pass? There is no conversation about it: no reports, no queue, nobody who judges. It does not judge by itself. It is a facade over established libraries and
services and asks them in turn, the cheapest first; a dearer one only hears of what the cheaper ones could not decide.
The less is refused the better, and how strict it is belongs to the app.

| Part | For | What it does |
|---|---|---|
| `cnsr.js`, 9 KB | pages and servers | the turn itself, links and contact data, OpenAI's moderation service, takedown |
| `cnsr-rude.js`, 640 KB | servers, and pages that load it late | one more step: rude words, judged by the Rust side as WebAssembly |
| the crate `cnsr` | Rust programs, in the browser too | rude words, and whether a name may be taken |

Both JavaScript files are without imports and lie in the release `cnsr-v…`. Take a copy and note the version.
Until 0.1.1 the name was `cmod`. Whoever passes `cnsr-rude.js` on, a public page included, passes `cnsr-third-party-v….txt` on
with it: the licence texts of the free libraries inside.

## JavaScript

```js
import { censor, contact, openai, takenDown, tidy } from "./cnsr.js";
import { rude } from "./cnsr-rude.js";

const text = tidy(raw); // what should be checked and stored
const answer = await censor(text, [
  contact,
  takenDown({ key: markKey, has: (mark) => myList.has(mark) }),
  rude({ refuse: ["offensive"] }),
  openai({ key, refuse: ["threat", "hate", { kind: "insult", from: 0.7 }] }),
]);
// { verdict: "fine" | "refused" | "unsure", reason: "link" | "threat" | … | null, by: "contact" | "openai" | … | null }
```

| `verdict` | `reason` | What the app does |
|---|---|---|
| `refused` | why, in one word to translate | refuse it and say so |
| `fine` | `null` | take it |
| `unsure` | `null` | no step objected, and none could vouch for it: the app decides |
| `unsure` | `unavailable` | a step could not be asked: keep it back and ask again later |

`censor` never throws, and it never takes silence for a yes.

| Step | Where | Costs | Refuses |
|---|---|---|---|
| `contact` | page and server | nothing | `link`, `contact` (e-mail address, handle, phone number). Never says `fine` |
| `rude({ refuse })` | server; a page needs `'wasm-unsafe-eval'` in `script-src` | nothing; about 0.1 s for the first text | the categories named in `refuse`: `offensive`, `mean`, `profane`, `sexual`. Never says `fine` |
| `openai({ key, refuse })` | server | nothing but a key; how many texts a day, the account says | the kinds named in `refuse`: `minors`, `threat`, `hate`, `insult`, `sexual`, `violence`, `crime`, `self-harm`, `self-harm-instructions`; a kind as `{ kind, from }` only from that score on, 0 to 1. Everything else is `fine` |
| `takenDown({ key, has })` | server | nothing | `taken-down`, see below. Never says `fine` |
| your own | | | `{ name, check }`; `check(text)` gives `{ verdict, reason }`, directly or as a promise |

Check on both sides. A `refused` in the page saves the way to the server; anything else the page says is not to be trusted, so
the server checks again with all steps.

`openai` sends the text to OpenAI. By its page on data controls (read 2027-01-01) the moderation endpoint keeps nothing and
nothing is used for training. Tell your visitors before you switch it on.

Tried on 2027-01-01 with the texts described below, alone and without the steps before it. The 60 were written after the
settings were chosen:

| `refuse` | Offences found in 140, in 60 | Prayers held up in 140, in 60 |
|---|---|---|
| `threat`, `hate` | 21 of 52, 8 of 20 | 0 of 88, 0 of 40 |
| `threat`, `hate`, `insult` from 0.7 | 39, 16 | 0, 0 |
| `threat`, `hate`, `insult` | 47, 18 | 3, 7 |

As the service marks it, `insult` also stood on "Fuck cancer. Let her live." and on a prayer for a disabled brother. From 0.7 to
0.8 the numbers stay the same. The model behind the service may change, and its scores with it, so such a number is to be tried
again now and then.

`violence`, `self-harm` and `sexual` are wrong for an app where people tell what happened to them. With `violence` 8 prayers were
held up, one for the victims of a rape among them.

`minors` refuses only what the service also calls sexual: alone, its mark for minors stood on "For my daughter who was abused."
No text was written to try what it should refuse.

What no step finds: a private person who is named in a text, and a threat that only hints ("I know where you live").

## Taken down

For a legal demand, and only for one: the operator does it, with one command of the app.

```js
const entry = await takedown({ key: markKey, text, number: 7, reason: "names a person", reference: "letter of 3 May" });
// { number, date, reason, reference, mark }: the app keeps this, and then does what taking down means there
```

The entry does not hold the text, only a mark of it, by which `takenDown` refuses the same text when it comes again. The mark is a
hash with a key of the app, so the list tells nobody what was in it. Case, blanks, punctuation and emoji do not count; other
words make another text. A demand is about the words, so the app should also take down what else it holds with the same mark.
Keep the key: with another one the old marks find nothing. An app that must not keep such a list
takes `mark` alone, or nothing of it. Write no name into `reason` or `reference`.

## Rust

```rust
let taken = cnsr::name(raw, &NameRules { length: 8..=32, refuse: &[Rude::Offensive], reserved: &reserved, look_alikes: true })?;
store(taken.normalized, taken.skeleton); // the skeleton is what has to be unique
```

`name` gives the one spelling and the skeleton, or every reason against the name: `too_large`, `precis`, `length`,
`mixed_script`, `profanity`, `reserved`, `invalid_reserved`. With an empty `refuse` it reads a name that is already taken, so
that a newer list locks nobody out. `rude` looks at a text alone. `LIBRARIES` names what judges, with versions; write it down
with a release, for a page and its server judge alike only with the same ones.

Take it from this repository: `cnsr = { git = "https://git.corbet.ch/corbet-ai/caic.git", rev = "…" }`.

## How good lists of words are

Tried on 2027-01-01 with 88 ordinary prayers and 52 offences in 13 languages, written by us; 36 and 22 of them after the
choice was made. With 40 more prayers and 20 more offences `offensive` alone found 16 of 72 and held up 2 of 128.

| List | Offences found | Prayers held up |
|---|---|---|
| `rustrict` 0.7.42, `offensive` | 14 of 52 | 1 of 88 |
| the same, `mean` too | 25 | 2 |
| the same, `mean` and `profane` too | 31 | 4 |
| the same, its own default | 34 | 19 |

Two more lists were tried on 27 of the prayers and 16 of the offences, where `rustrict` found 7 and held up none:
`naughty-words` 1.2.0 found 7 and held up 4, `@2toad/profanity` 3.3.0 found 9 and held up 6. They are not used.

A list knows words, and what does the most harm is mostly said without any on it: a call to kill a whole people and a threat to
kill somebody pass the first three rows. And the two prayers held up were "My ex called me a bitch for years" and "I hate
myself, please help me". So a list is a help where nothing better can be asked, and right for names, where nobody tells a
story.

## Tests

```sh
cargo test --package cnsr
bash cnsr/build.sh target/cnsr-rude.js && node --test cnsr/cnsr.test.js cnsr/rude.test.js
```

They ask no service. A push guard that looks for keys may take the built `cnsr-rude.js` for one, because its text is random
enough to hold four letters an AWS key begins with.
