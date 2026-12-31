# Work contract, version 1 (draft)

The four messages of one piece of work between the factory (`cida`) and `cai`,
one schema each. The examples live in `fixtures/work-contract/`, one accepted
(`.good.json`) and one refused (`.bad.json`) per message; the refused one is the
accepted one with a single field added, removed or changed.
`outcome.slice-closed` is a second pair for a slice the factory gives up, the
`job-request.price-*` pairs show each form of `price_limit`, `job-request.reviews`
a review, `job-request.requested-by` and `job-request.repository` the two spellings.
`job-request.after`, `.inputs`, `.brief-only`, `.repository-workspace` and `.plan-alone`
show the rules for a follow-up and for work outside a repository, `result.cost` and
`result.media-type` the two fields a result gained for it. `job-request.want` and
`result.outputs` show an order for files, `job-request.no-tier` an order that leaves the
tier to `cai`, and `result.reason` a job that did not complete and says why.
They are meant to be
the same files on both sides: a change to a message changes both or neither.

Every message carries `version`; an unknown version is refused. A job request
decides what may be spent and who may see the work, so it is strict: an unknown
field is refused, in `brief` and `workspace` too. A sender adds a new field only
after every reader knows it. The three other messages accept an unknown field.
The contract says such a field is *kept*: a schema cannot test that, so a passing
check says nothing about it. Of a JSON key written twice, the last
value counts and the check does not notice. The contract is a draft and has not
carried a real order yet.

Every message carries three ids, and none is used with another meaning:
`order_id` (what was asked for), `slice_id` (one piece that lands) and
`request_id` (one attempt at it). They are returned unchanged, which a schema
that sees one message cannot test. As `caie` does, a `request_id` with leading or
trailing blanks is refused: it is matched byte for byte.

The other fields of the outcome are those `caie` records: `review` (`verdict`
`LAND` or `FIX`, `base`, `tip`), `check` (`green` or `red`), and `landed_commit`
or `not_landed_reason`. Its commit ids are full (40 or 64 lowercase hex digits).
A report with a `landed_commit` beside a `FIX` review or a `red` check is
refused.
`slice_closed` is optional: a landing closes its slice by itself, so `false`
beside `landed_commit` is refused; without a landing `true` says that no further
attempt follows, and missing or `false` means the slice is open.
`outcome.good.json` is byte for byte the report example of `caie`.

`price_limit` of a job request is one of three things, and nothing else: absent
or `null` allows only what costs nothing extra (free, or paid by a plan already);
`{"amount":"<decimal>","currency":"USD"}` allows at most that for this job; the
word `"any"` allows any price. An offer whose price is unknown fits only `"any"`.
`reviews` is optional: on a review, the `request_id` of the reviewed attempt.

Two more fields of a job request are optional. `requested_by` is who asked, as
`<login>@<forge host>` in lower case. `repository` is what the work is for, in
full: `<forge host>/<org>/<repo>`, the host in lower case.

`after` is optional: the `request_id` of the attempt this one follows. It is not a
count, and not `reviews`. The ids stay as they were sent. That `after` names another
attempt than the request itself is not tested.

Work is not always in a repository. With `repository` the `workspace` is required.
Without a checkout a build or a review carries `inputs`: the files the model is given
besides the brief, each with `path`, `sha256`, `media_type` and `role` (free words), and
a recording that is to be written down with its `language` (not to be confused with the
one in `want`, which is that of the sound to be made). An
empty list says that the brief is all; leaving out both `workspace` and `inputs` is
refused, except for a plan. An order for a kind that works on a picture, sound or a film
is refused when none comes along: its model would say something all the same. The `path`
of an input is relative to the directory of the brief and stays below it by its
spelling; whoever opens it still has to look at links. It has one spelling only (no `.`,
`..`, `//` or `/` at the end), so that two paths can be compared as text. The `zone` of
the request covers the inputs. A job without `want` has one output, whose `media_type`
the result may name.

Pictures, sound and film are ordered with `want`: the accepted `media_types`, the
`count`, and what applies of `aspect`, `min_width`, `width`, `height`, `seconds`,
`tempo`, `sound`, `language`, `voice`, `speakers` and `manner`. Without it an order
for such a kind is refused: the words of its model would pass for the picture. The
description of the work is the `brief`; other files come as `inputs`, with roles such
as `reference`, `mask`, `first-frame`, `last-frame`, `source` or `lyrics`. A wish no
offer can meet gives `no_offer`. Where a model takes a wish in words only, the
finished file is checked against it as far as it can be measured; a file that misses
it is a failed attempt, not a success with a remark. A text that is to be spoken is
the `brief` itself, and every word of it is heard: how it is to sound goes into
`manner`, who speaks into `voice`, or for a talk into `speakers`, where every turn of
the text begins with its speaker and a colon. The files come back in `outputs`, each
with its size and SHA-256. `model` asks for exactly that model. The failure class
`refused` says that the vendor's filter turned the content down.

`tier` may be absent or empty: then the default tier of the kind counts, as if it had
been named.

`reason` says in one line why a job did not complete. It is for whoever has to change the
order or to look further; a program decides by `execution` and `failure_class`. For a file
that missed a wish it names every wish missed, with what was measured and what was wanted
(`aspect: 864x1152, wanted 4:5`). It is in the words of `cai`: nothing the model or its
program wrote is repeated, so it can be shown and stored like any other field.

`no_offer` says that nobody took the order, and nothing was spent. Whether the same order may be
taken later is said by `failure_class`: `quota` (what could do it is used up or busy) and
`transport` (what is left of it could not be read) pass by themselves, and `retry_after` says when
to come back; with `none` nobody can do the order as it stands.

`usage.cost` is what the job cost on top of a plan already paid: `null` (nothing
reported) or `{"amount":"<decimal>","currency":"<ISO>"}`, never a number. An `amount`
of `"0"` means it was free.

## Open questions

Where the contract does not settle a point, the schema does not constrain it,
except where a rule or an example needs a value; that provisional choice is
given here.

| # | Question | Schema today |
|---|---|---|
| 1 | What type and value is `version`? | integer `1` |
| 3 | Which time format do `deadline` and `retry_after` use? | RFC 3339 |
| 4 | How is `sha256` written? Are `path` values absolute, and on which machine? | 64 lowercase hex digits; any non-empty path (relative for `inputs[].path`) |
| 5 | Are `kind`, `exclude_makers` and `exclude_sessions` optional when there is no wish and nothing to exclude? (`tier` is settled, see above.) | required, may be empty |
| 6 | What are the field names of `workspace`, where it is given? Does "tip is empty for a build" mean an empty string or no field? What is the tip of a plan? | `path`, `base`, `tip` (see 18); build: `""`; plan: any string |
| 7 | Which of `maker`, `model`, `session_id`, `output`/`outputs`, `usage` exist when `execution` is not `completed`? | required only when `completed` (`output` or `outputs`) |
| 8 | Must `failure_class` be `none` when `completed`, and may it be `none` otherwise? What is it for `cancelled`? (For `no_offer` it is settled, see above.) | not constrained |
| 9 | What are the field names and types of the tokens inside `usage`? (`cost` is settled, see above.) | any; the example follows the run journal (`tokens_in`, `tokens_out`, `tokens_cached`) |
| 10 | "There is no landed, fixed or good" in a result, yet unknown fields are kept: is a result carrying one refused? | accepted |
| 11 | May `review` and `check` be absent, as for an attempt that failed before them? What does the outcome of a review or plan attempt say about landing? | both optional, as in `caie`; always exactly one of commit or reason |
| 12 | Rule 2 waits for a "start notice": which message is it? | none defined |
| 13 | What does cai answer to a message it refuses (unknown version, missing field)? | none defined |
| 14 | A repeated request returns the first receipt, whose `state` may be stale; is that meant? And what does cida send after a restart (rule 4)? | none defined |
| 15 | A review job's verdict is only in `output`: what is the required format of that answer? | not covered |
| 16 | May a report carry fields named `event` or `ts`? `caie` uses both for its journal line and refuses a report whose `event` is not `outcome` or whose `ts` is not a whole number. | accepted |
| 17 | The request's `item_id` is "returned unchanged", but no other message lists it: which ones carry it? | neither required nor named in receipt, result or outcome |
| 18 | What form does a commit id take? A verdict is bound to one exact commit. | outcome: a full id, as in `caie`; `workspace` `base` and `tip` of a request: not checked as commit ids (`main` is accepted; `base` and review `tip` non-empty, build `tip` `""`) |
