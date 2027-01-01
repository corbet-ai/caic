# cmod: moderation in steps

`cmod` answers one question: does this text pass? It does not judge by itself. It is a facade over established rules and
services and asks them in turn, the cheapest first; a dearer one only hears of what the cheaper ones could not decide.
The less is refused the better, and how strict it is belongs to the app.

```js
import { contact, moderate, openai, tidy } from "./cmod.js";

const text = tidy(raw); // what should be checked and stored
const answer = await moderate(text, [contact, openai({ key, refuse: ["minors", "threat", "hate"] })]);
// { verdict: "fine" | "refused" | "unsure", reason: "link" | "threat" | … | null, by: "contact" | "openai" | null }
```

`cmod.js` is one file without imports (6 KB), for a page and for a server. Take a copy and note the commit it is from.

## The answer

| `verdict` | `reason` | What the app does |
|---|---|---|
| `refused` | why, in one word to translate | refuse it and say so |
| `fine` | `null` | take it |
| `unsure` | `null` | no step objected, and none could vouch for it: the app decides |
| `unsure` | `unavailable` | a step could not be asked: keep it back and ask again later |

`moderate` never throws, and it never takes silence for a yes.

## The steps

| Step | Where | Costs | Refuses |
|---|---|---|---|
| `contact` | page and server | nothing | `link`, `contact` (e-mail address, handle, phone number). Never says `fine` |
| `openai({ key, refuse })` | server | nothing but a key; the free tier allows 5,000 texts a day | the kinds named in `refuse`: `minors`, `threat`, `hate`, `insult`, `sexual`, `violence`, `crime`, `self-harm`, `self-harm-instructions`. Everything else is `fine` |
| your own | | | `{ name, check }`; `check(text)` gives `{ verdict, reason }`, directly or as a promise |

Check on both sides. A `refused` in the page saves the way to the server; anything else the page says is not to be trusted, so
the server checks again with all steps.

`openai` sends the text to OpenAI. By its page on data controls (read 2027-01-01) the moderation endpoint keeps nothing and
nothing is used for training. Tell your visitors before you switch it on.

What no step finds: a private person who is named in a text.

Why there is no list of bad words: two established ones (`naughty-words` 1.2.0, `@2toad/profanity` 3.3.0) were tried on
2027-01-01 with 27 ordinary prayers and 16 offences. They missed 9 and 7 of the offences, both of them "kill all …" and a
threat to kill somebody, and held up 4 and 6 of the prayers, one for gay people and one for a son in prison among them. A
list knows words, and what does harm is mostly said without any on it.

## Tests

`node --test cmod/cmod.test.js` from the folder above. They ask no service.
