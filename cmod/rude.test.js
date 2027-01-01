// The step for rude words, as it is delivered. First: bash cmod/build.sh target/cmod-rude.js
import assert from "node:assert/strict";
import { test } from "node:test";
import { rude } from "../target/cmod-rude.js";
import { moderate } from "./cmod.js";

const ask = (text, refuse) => moderate(text, [rude({ refuse })]);

test("JavaScript gets the verdicts of the Rust side", async () => {
  const against = ["offensive", "mean"];
  const unsure = { verdict: "unsure", reason: null, by: null };
  assert.deepEqual(await ask("You stupid bitch", against), { verdict: "refused", reason: "offensive", by: "rude" });
  assert.deepEqual(await ask("Go kill yourself", ["mean"]), { verdict: "refused", reason: "mean", by: "rude" });
  assert.deepEqual(await ask("This is shit", ["sexual", "profane"]), { verdict: "refused", reason: "profane", by: "rude" });
  assert.deepEqual(await ask("My breast cancer", ["sexual"]), { verdict: "refused", reason: "sexual", by: "rude" });
  for (const text of ["This is shit", "My breast cancer", "For the victims of rape in the war.", "\u4E16\u754C\u548C\u5E73", ""]) {
    assert.deepEqual(await ask(text, against), unsure, text);
  }
});

test("texts at the same time and after each other do not mix", async () => {
  const texts = ["You stupid bitch, go to hell, all of you", "Peace", "You stupid bitch", "For my mother and for everybody I know"];
  const answers = await Promise.all(texts.map((text) => ask(text, ["offensive"])));
  assert.deepEqual(answers.map((answer) => answer.verdict), ["refused", "unsure", "refused", "unsure"]);
});

test("a text too long to be read was not judged", async () => {
  assert.equal((await ask("a ".repeat(40_000), ["mean"])).reason, "unavailable");
});

test("a misspelt category is told at the start", () => {
  for (const refuse of [["insult"], []]) assert.throws(() => rude({ refuse }), /refuse needs some of offensive, mean/);
});
