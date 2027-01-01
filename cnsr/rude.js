/**
 * A step for cnsr: rude words, judged by the library `rustrict` in WebAssembly. Costs no call and no key, but 650 KB, so a page
 * loads it only when somebody begins to write. It starts with the first text.
 *
 * Made by build.sh, which puts the WebAssembly in the place marked below. See README.md.
 * SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
 */

const WASM = "@WASM@";

/** The library's own categories, in the order of the Rust side. */
const RUDE = ["offensive", "mean", "profane", "sexual"];

let started; // one start for all texts

async function start() {
  const { instance } = await WebAssembly.instantiate(Uint8Array.from(atob(WASM), (c) => c.charCodeAt(0)));
  return instance.exports;
}

/**
 * Refuses a text with rude words of the categories in `refuse`; the category is the reason. It never says "fine", because a
 * threat in clean words is not found. A hit is a hint and no proof: a visitor who quotes an insult is refused as well.
 */
export function rude({ refuse }) {
  const unknown = refuse.filter((category) => !RUDE.includes(category));
  // A misspelt category would let through for ever what it was meant to stop.
  if (unknown.length || !refuse.length) throw new Error(`cnsr: refuse needs some of ${RUDE.join(", ")}; unknown: ${unknown.join(", ") || "none"}`);
  const bits = refuse.reduce((sum, category) => sum | 1 << RUDE.indexOf(category), 0);
  return {
    name: "rude",
    async check(text) {
      const rust = await (started ??= start());
      const bytes = new TextEncoder().encode(text);
      if (bytes.length > rust.room_size()) throw new Error("text longer than 64 KB");
      new Uint8Array(rust.memory.buffer, rust.room(), bytes.length).set(bytes);
      const found = rust.rude(bytes.length, bits);
      if (found < 0) throw new Error("text not readable");
      return found ? { verdict: "refused", reason: RUDE[found - 1] } : { verdict: "unsure" };
    },
  };
}
