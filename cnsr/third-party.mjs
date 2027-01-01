// third-party.mjs FILE: writes the licence texts of the free libraries inside cnsr-rude.js. Their licences ask that these come along
// wherever a copy goes, so the release carries this file beside the JavaScript.
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const command = ["metadata", "--format-version", "1", "--locked", "--filter-platform", "wasm32-unknown-unknown"];
const meta = JSON.parse(execFileSync("cargo", command, { cwd: import.meta.dirname, encoding: "utf8", maxBuffer: 1e9 }));
const packages = new Map(meta.packages.map((one) => [one.id, one]));
const nodes = new Map(meta.resolve.nodes.map((one) => [one.id, one]));
const cnsr = meta.packages.find(({ name }) => name === "cnsr");
const inside = new Set();
(function walk(id) {
  for (const { pkg, dep_kinds: kinds } of nodes.get(id).deps) {
    // What only helps to compile does not end up in the file: build and test dependencies, and macros.
    const helper = !kinds.some(({ kind }) => kind === null) || packages.get(pkg).targets.some(({ kind }) => kind.includes("proc-macro"));
    if (helper || inside.has(pkg)) continue;
    inside.add(pkg);
    walk(pkg);
  }
})(cnsr.id);

// Sorted by code unit, not by the language of the machine: the same commit has to give the same file everywhere.
const libraries = [...inside].map((id) => packages.get(id)).sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
const texts = new Map(); // each text once, with everything it belongs to
// Some say "MIT" and bring no text. Rust's own library is inside as well, and cargo does not list it.
const without = [{ name: "the Rust standard library", authors: ["The Rust Project Contributors"], repository: "https://github.com/rust-lang/rust" }];
for (const one of libraries) {
  // All of them can be had under MIT so far. Another licence may ask for more, so a person has to look at it first.
  if (!/\bMIT\b/.test(one.license ?? "")) throw new Error(`${one.name} ${one.version} is not under MIT: ${one.license}`);
  const folder = dirname(one.manifest_path);
  // The plain or the MIT text, and the one Unicode asks for because of its tables.
  const files = readdirSync(folder).filter((file) => /^licen[sc]e(.*(mit|unicode).*|\.\w+)?$/i.test(file)).sort();
  if (!files.length) without.push(one);
  for (const file of files) {
    const text = readFileSync(join(folder, file), "utf8").replaceAll("\r\n", "\n").trim();
    texts.set(text, [...(texts.get(text) ?? []), `${one.name} ${one.version}`]);
  }
}
const mit = [...texts.keys()].map((text) => text.match(/^permission is hereby granted, free of charge[^]*/im)?.[0]).find(Boolean);
if (!mit) throw new Error("no library brings the MIT text any more");
const owners = without.map(({ name, version, authors, repository }) => `${name}${version ? ` ${version}` : ""}
  Copyright (c) ${authors.map((author) => author.replace(/\s*<.*/, "")).join(", ") || `the authors of ${repository}`}
  ${repository}`);
texts.set(`${owners.join("\n")}\n\n${mit}`, ["Under the MIT License"]);

const line = "=".repeat(80);
const parts = [...texts].map(([text, names]) => `${line}\n${names.join(", ")}\n${line}\n\n${text}\n`);
writeFileSync(process.argv[2], `cnsr-rude.js contains the free libraries named below.\ncnsr itself: ${cnsr.license}, ${cnsr.repository}\n\n${parts.join("\n")}`);
