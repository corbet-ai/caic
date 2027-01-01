// No test asks a service: a stand-in gives the answers, in the form of OpenAI's reference.
import assert from "node:assert/strict";
import { test } from "node:test";
import { censor, contact, mark, openai, takedown, takenDown, tidy } from "./cnsr.js";

const step = (name, verdict, reason) => ({ name, check: () => ({ verdict, reason }) });
const never = { name: "never", check: () => assert.fail("nobody should have asked this step") };

test("the first step that decides ends it, and only an unsure one leads on", async () => {
  const unsure = step("a", "unsure");
  assert.deepEqual(await censor("x", [unsure, step("b", "fine"), never]), { verdict: "fine", reason: null, by: "b" });
  assert.deepEqual(await censor("x", [unsure, step("b", "refused", "hate"), never]), { verdict: "refused", reason: "hate", by: "b" });
  assert.deepEqual(await censor("x", [unsure, unsure]), { verdict: "unsure", reason: null, by: null });
  assert.deepEqual(await censor("x", []), { verdict: "unsure", reason: null, by: null });
});

test("a step that fails has not decided, and its error stays inside", async () => {
  const broken = { name: "broken", check: async (text) => { throw new Error(text); } };
  assert.deepEqual(await censor("private", [broken]), { verdict: "unsure", reason: "unavailable", by: null });
  assert.deepEqual(await censor("private", [broken, step("b", "fine")]), { verdict: "fine", reason: null, by: "b" });
  // What nobody has said is not "fine".
  for (const said of [undefined, null, true, "fine", { verdict: "yes" }]) {
    assert.equal((await censor("x", [{ name: "odd", check: () => said }])).verdict, "unsure");
  }
});

test("tidy takes what is invisible and leaves what a script or an emoji needs", () => {
  assert.equal(tidy("  For\u200B my \n\n mother\u202E. "), "For my mother.");
  for (const whole of ["\u{1F469}\u200D\u{1F467}", "\u0645\u06CC\u200C\u062E\u0648\u0627\u0647\u0645"]) assert.equal(tidy(whole), whole);
  assert.equal(tidy("u\u0308"), "\u00FC");
});

test("links, addresses and numbers to call are refused, ordinary sentences are not", async () => {
  const says = async (text) => (await censor(tidy(text), [contact])).reason;
  for (const t of ["see https://example.org now", "go to www.example", "buy at example.com", "example.ch/win", "ex\u200Dample.com", "\uFF45\uFF58\uFF41\uFF4D\uFF50\uFF4C\uFF45\uFF0E\uFF43\uFF4F\uFF4D", "at 192.168.0.1"]) assert.equal(await says(t), "link", t);
  for (const t of ["a.b@example.org", "find me @somebody", "me (at) somewhere", "call +41 79 123 45 67", "0791234567", "555-123-4567 please", "\u0660\u0667\u0669\u0661\u0662\u0663\u0664\u0665"]) assert.equal(await says(t), "contact", t);
  for (const t of ["For peace in 2027.", "I hope.Please let her live.", "Health for 2027-2030", "Born on 31.12.2026", "Three children, 2 dogs", "\u4E16\u754C\u548C\u5E73"]) assert.equal(await says(t), null, t);
});

const ALL = ["harassment", "harassment/threatening", "hate", "hate/threatening", "illicit", "illicit/violent", "self-harm", "self-harm/instructions", "self-harm/intent", "sexual", "sexual/minors", "violence", "violence/graphic"];
/** A service that finds these categories, and what it was asked. */
function service(found, { status = 200, known = ALL, scores } = {}) {
  const asked = [];
  const fetch = async (url, how) => {
    asked.push({ url, ...how, body: JSON.parse(how.body) });
    return Response.json({ results: [{ flagged: found.length > 0, categories: Object.fromEntries(known.map((c) => [c, found.includes(c)])), category_scores: scores }] }, { status });
  };
  return { asked, fetch };
}
const ask = (refuse, s) => censor("the text", [openai({ key: "not-a-key", refuse, fetch: s.fetch })]);

test("the app says what does not pass, everything else the service marks does", async () => {
  const strict = ["minors", "threat", "hate"];
  assert.deepEqual(await ask(strict, service([])), { verdict: "fine", reason: null, by: "openai" });
  // A text about war, suicide or an abused child is marked by the service too.
  for (const found of [["violence", "self-harm", "self-harm/intent", "harassment"], ["sexual/minors", "violence"]]) {
    assert.equal((await ask(strict, service(found))).verdict, "fine");
  }
  for (const [found, reason] of [[["sexual", "sexual/minors"], "minors"], [["harassment/threatening"], "threat"], [["hate", "hate/threatening"], "threat"], [["hate"], "hate"]]) {
    assert.deepEqual(await ask(strict, service(found)), { verdict: "refused", reason, by: "openai" });
  }
});

test("the text goes out once, with the key in the header alone", async () => {
  const s = service([]);
  await ask(["hate"], s);
  assert.equal(s.asked.length, 1);
  const [{ url, method, headers, body }] = s.asked;
  assert.deepEqual([url, method, headers.Authorization], ["https://api.openai.com/v1/moderations", "POST", "Bearer not-a-key"]);
  assert.deepEqual(body, { model: "omni-moderation-latest", input: "the text" });
});

test("no answer, a refusal or other words than expected are never taken for a yes", async () => {
  const unavailable = { verdict: "unsure", reason: "unavailable", by: null };
  for (const status of [401, 429, 500]) assert.deepEqual(await ask(["hate"], service([], { status })), unavailable);
  assert.deepEqual(await ask(["hate"], service([], { known: ["harassment"] })), unavailable);
  for (const fetch of [async () => { throw new TypeError("no network"); }, async () => Response.json({}), async () => new Response("<html>")]) {
    assert.deepEqual(await ask(["hate"], { fetch }), unavailable);
  }
});

test("a kind with a score of its own is found from there on, and the others as the service marks them", async () => {
  const refuse = ["hate", { kind: "insult", from: 0.7 }];
  // The service marks an insult from about 0.4 on, and then also a prayer for a disabled brother.
  assert.equal((await ask(refuse, service(["harassment"], { scores: { harassment: 0.42 } }))).verdict, "fine");
  assert.equal((await ask(refuse, service(["harassment"], { scores: { harassment: 0.7 } }))).reason, "insult");
  assert.equal((await ask(refuse, service(["hate"], { scores: { harassment: 0.1, hate: 0.1 } }))).reason, "hate");
  for (const scores of [undefined, {}]) assert.equal((await ask(refuse, service([], { scores }))).reason, "unavailable");
});

test("a misspelt kind or an impossible score is told at the start", () => {
  for (const refuse of [["hates"], ["hate", "toString"], [], [{ kind: "insult", from: 70 }], [{ kind: "insult", from: 0 }], [{ kind: "insult", from: "0.7x" }]]) assert.throws(() => openai({ key: "k", refuse }), /refuse needs some of minors, threat/);
});

test("a text taken down does not come back, and the list does not tell it", async () => {
  const text = "For A. B., who owes me money!";
  const entry = await takedown({ key: "secret", text, number: 7, reason: "names a person", reference: "letter of 3 May" });
  assert.deepEqual({ ...entry, date: "", mark: "" }, { number: 7, date: "", reason: "names a person", reference: "letter of 3 May", mark: "" });
  assert.match(entry.date, /^\d{4}-\d\d-\d\d$/);
  assert.match(entry.mark, /^[0-9a-f]{64}$/);
  const list = new Set([entry.mark]);
  const ask = (again, key = "secret") => censor(again, [takenDown({ key, has: async (one) => list.has(one) })]);
  assert.deepEqual(await ask(text), { verdict: "refused", reason: "taken-down", by: "takedown" });
  assert.equal((await ask("for a b who OWES me  money \u{1F64F}")).verdict, "refused");
  assert.equal((await ask("For A. C., who owes me money!")).verdict, "unsure");
  assert.equal((await ask(text, "another")).verdict, "unsure");
  // A list that cannot be read has not said no.
  const broken = takenDown({ key: "secret", has: async () => { throw new Error("no database"); } });
  assert.equal((await censor(text, [broken])).reason, "unavailable");
});

test("marks stay the same for years, and emoji alone are a text too", async () => {
  assert.equal(await mark("secret", "Peace, on Earth."), "ff278c268a4c0047d55ff08851778432b791e73d36185bfb425d978e615cf123");
  assert.notEqual(await mark("secret", "\u{1F64F}"), await mark("secret", "\u{1F622}"));
});

test("nothing is taken down without a demand that can be named", async () => {
  const whole = { key: "secret", text: "x", number: 7, reason: "r", reference: "d" };
  for (const without of ["number", "reason", "reference", "key"]) await assert.rejects(takedown({ ...whole, [without]: "" }), new RegExp(without));
  assert.throws(() => takenDown({ has: () => false }), /needs a key/);
});
