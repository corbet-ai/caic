#!/usr/bin/env bash
# build.sh FILE: makes the step for rude words, rude.js with the WebAssembly inside, as one JavaScript file without imports.
set -euo pipefail
mkdir -p "$(dirname "$1")"
out=$(realpath "$1")
cd "$(dirname "$0")"
cargo rustc --locked --package cmod --lib --crate-type cdylib --profile wasm --target wasm32-unknown-unknown
target=$(cargo metadata --format-version 1 --no-deps --locked | jq -r .target_directory)
# The file goes through a pipe: as an argument it would be longer than a command line may be.
base64 -w 0 "$target/wasm32-unknown-unknown/wasm/cmod.wasm" | jq -Rj --rawfile js rude.js '. as $wasm | $js | sub("@WASM@"; $wasm)' > "$out"
