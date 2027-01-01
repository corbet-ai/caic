/**
 * cmod: does this text pass? Several steps in a row, the cheapest first, and a dearer one only for what the cheaper ones could
 * not decide. For a page and for a server; one file without imports, so that either can take it as it is.
 *
 * The steps judge by established rules and services; how strict they are is said by the app. See README.md.
 * SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
 */

/**
 * Ask the steps one after the other until one has decided.
 *
 * A step is `{ name, check }`; `check(text)` gives `{ verdict, reason }`, directly or as a promise:
 *   "fine"     nothing speaks against it, nobody else is asked
 *   "refused"  it does not pass, and `reason` says why in one word the app can translate
 *   "unsure"   this step cannot tell, the next one is asked
 * The answer is `{ verdict, reason, by }`, `by` being the step that decided. It never throws: a step that fails has not decided,
 * and "fine" is only ever said by a step. Is the answer "unsure", the app decides; with the reason "unavailable" a step
 * could not be asked, and asking again later may help.
 */
export async function moderate(text, steps) {
  let unavailable = false;
  for (const { name, check } of steps) {
    let said;
    // What went wrong is not handed on or logged: an error may quote the text, and the text may be private.
    try { said = await check(text); } catch { unavailable = true; continue; }
    if (said?.verdict === "refused") return { verdict: "refused", reason: said.reason ?? null, by: name };
    if (said?.verdict === "fine") return { verdict: "fine", reason: null, by: name };
  }
  return { verdict: "unsure", reason: unavailable ? "unavailable" : null, by: null };
}

// Invisible things: direction marks and overrides, which make a text read other than it is stored, and blanks of no width.
// The two joiners (U+200C, U+200D) stay: Persian and Indian scripts and many emoji are wrong without them.
const UNSEEN = /[\p{Bidi_Control}\u00AD\u180E\u200B\u2060-\u2064\u206A-\u206F\uFEFF\u{E0000}-\u{E007F}]/gu;

/** The text as it should be checked and stored: one spelling of each letter, nothing invisible, single blanks. */
export function tidy(raw) {
  return raw.normalize("NFC").replace(UNSEEN, "").replace(/\s+/gu, " ").replace(/\p{Cc}/gu, "").replace(/ +/g, " ").trim();
}

const MAIL = /[^\s@]+@[^\s@]+\.[^\s@]+|@[\p{L}\p{N}_]{2,}|[([{]\s*at\s*[)\]}]/u;
// A list of endings, not "any letters after a dot": a missing blank after a full stop must not turn a sentence into a link.
const LINK = /[a-z][a-z0-9+.-]*:\/\/|www\.|\b(?:mailto|tel):|[\p{L}\p{N}-]\.(?:com|net|org|info|biz|io|co|me|ch|de|at|fr|it|es|nl|uk|us|ru|cn|in|br|jp|pl|eu|app|dev|xyz|ly|gg|tv|ai|shop|online|site|link|top|club|page|gl|cc)(?![\p{L}\p{N}])|[\p{L}\p{N}-]\.\p{L}{2,}\/|(?:\d{1,3}\.){3}\d{1,3}/u;
// Dates and spans of years are digits too, and no numbers to call.
const DATES = /(?<!\d)(?:\d{1,2}[./]\d{1,2}[./](?:19|20)\d\d|(?:19|20)\d\d\s*[-\u2013/]\s*(?:19|20)\d\d)(?!\d)/g;
const PHONE = /\p{Nd}(?:[\s().\/\u2010-\u2015-]*\p{Nd}){6,}/u;

/** Refuses ways to reach somebody: "link", or "contact" for an e-mail address, a handle or a phone number. Costs nothing. */
export const contact = {
  name: "contact",
  check(text) {
    // Looked at with wide letters and digits made plain and joiners gone, so that neither hides an address.
    const plain = text.normalize("NFKC").replace(/\p{Cf}/gu, "").toLowerCase();
    if (MAIL.test(plain)) return { verdict: "refused", reason: "contact" };
    if (LINK.test(plain)) return { verdict: "refused", reason: "link" };
    if (PHONE.test(plain.replace(DATES, " "))) return { verdict: "refused", reason: "contact" };
    return { verdict: "unsure" }; // no address in it says nothing about the rest
  },
};

/** Our words for the kinds of harm, and what the service has to find for each. An app stays as it is when the service changes. */
const KINDS = {
  // Both, because "For my daughter who was abused." is marked with the first alone: of minors, and not sexual.
  minors: (found) => found("sexual/minors") && found("sexual"),
  threat: (found) => found("harassment/threatening") || found("hate/threatening"),
  hate: (found) => found("hate"),
  insult: (found) => found("harassment"),
  sexual: (found) => found("sexual"),
  violence: (found) => found("violence") || found("violence/graphic"),
  crime: (found) => found("illicit") || found("illicit/violent"),
  "self-harm": (found) => found("self-harm") || found("self-harm/intent"),
  "self-harm-instructions": (found) => found("self-harm/instructions"),
};

/**
 * Asks OpenAI's moderation service: free of charge, any language, needs a key, so it belongs on a server and never in a page.
 * The text goes to OpenAI.
 *
 * `refuse` names the kinds of harm that do not pass (the keys of KINDS); the first one found is the reason. Whatever else the
 * service notices passes, because it also marks a text that merely speaks of death, war or illness.
 */
export function openai({ key, refuse, fetch = globalThis.fetch }) {
  const unknown = refuse.filter((kind) => !Object.hasOwn(KINDS, kind));
  // A misspelt kind would let through for ever what it was meant to stop.
  if (unknown.length || !refuse.length) throw new Error(`cmod: refuse needs some of ${Object.keys(KINDS).join(", ")}; unknown: ${unknown.join(", ") || "none"}`);
  return {
    name: "openai",
    async check(text) {
      const response = await fetch("https://api.openai.com/v1/moderations", {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: `Bearer ${key}` },
        body: JSON.stringify({ model: "omni-moderation-latest", input: text }),
        signal: AbortSignal.timeout(10_000), // an answer takes well under a second; this ends a call that hangs
      });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const { categories } = (await response.json()).results[0];
      const found = (category) => {
        // Absent is not "no": the service has changed its words, and nobody has looked at this.
        if (categories[category] === undefined) throw new Error("category missing");
        return categories[category];
      };
      const reason = refuse.find((kind) => KINDS[kind](found));
      return reason ? { verdict: "refused", reason } : { verdict: "fine" };
    },
  };
}
