#!/usr/bin/env bash
# The files of a release, made by the release run (`cidr release build`; the tests ran on the commit). For caic: one static x86_64
# Linux executable (musl, linked by the toolchain's own rust-lld), named caic-v<version>-x86_64-unknown-linux-musl. The crate
# has no C or TLS dependencies, so no musl C compiler is needed. For cnsr: its two JavaScript files and the licence texts. The version and the output
# directory come from the release run; promotion adds SHA256SUMS.
set -euo pipefail
umask 022
: "${CIDR_RELEASE_DIR:?run by cidr release build}"
: "${CIDR_RELEASE_VERSION:?run by cidr release build}"
: "${CIDR_RELEASE_PROGRAM:?run by cidr release build}"
# cidr hands one program per build (`CIDR_RELEASE_PROGRAM` is that program's name in .ci/release.toml); only it is built.
case "$CIDR_RELEASE_PROGRAM" in
  caic) target=x86_64-unknown-linux-musl; manifest=Cargo.toml ;;
  cnsr) target=wasm32-unknown-unknown; manifest=cnsr/Cargo.toml ;;
  *) echo "CIDR_RELEASE_PROGRAM=$CIDR_RELEASE_PROGRAM names no released program" >&2; exit 1 ;;
esac
root=$(git rev-parse --show-toplevel)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git -C "$root" archive HEAD | tar -x -C "$work"
cd "$work"
export CARGO_TARGET_DIR="$work/target"
# No compiler cache or wrapper of the job's environment may touch the release's bytes: the same commit must give the same file on any
# machine (a rebuild by a reviewer compares the checksum).
export RUSTC_WRAPPER='' RUSTC_WORKSPACE_WRAPPER='' CARGO_BUILD_RUSTC_WRAPPER='' CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER=''
# The runner slot's cache profile sets CARGO_INCREMENTAL=1, which lays the code out differently: the release is never incremental.
export CARGO_INCREMENTAL=0

# The locked sources are fetched first, so that every directory the build reads from exists when the path prefixes are listed below
# (a cargo home that has never built this tree holds none of them yet, and its paths would stay in the binary).
cargo fetch --locked --target "$target"

sysroot=$(rustc --print sysroot)
host=$(rustc -vV | sed -n 's/^host: //p')
cargo_home=${CARGO_HOME:-$HOME/.cargo}
# Build paths end up in panic messages: map every local prefix to a neutral one, so the binary names no machine.
remap=(--remap-path-prefix="$work=/src" --remap-path-prefix="$sysroot=/rustc")
for src in "$cargo_home"/registry/src/*/ "$cargo_home"/git/checkouts/; do
  [ -d "$src" ] && remap+=(--remap-path-prefix="${src%/}=/cargo")
done
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$sysroot/lib/rustlib/$host/bin/rust-lld"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C linker-flavor=ld.lld -C target-feature=+crt-static -C strip=symbols ${remap[*]}"
grep -q "^version = \"$CIDR_RELEASE_VERSION\"$" "$work/$manifest" || { echo "$manifest does not say version $CIDR_RELEASE_VERSION" >&2; exit 1; }
rustc -vV >&2

if [ "$CIDR_RELEASE_PROGRAM" = cnsr ]; then
  export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="${remap[*]}"
  rude="$CIDR_RELEASE_DIR/cnsr-rude-v${CIDR_RELEASE_VERSION}.js"
  bash cnsr/build.sh "$rude"
  install -m 0644 cnsr/cnsr.js "$CIDR_RELEASE_DIR/cnsr-v${CIDR_RELEASE_VERSION}.js"
  node cnsr/third-party.mjs "$CIDR_RELEASE_DIR/cnsr-third-party-v${CIDR_RELEASE_VERSION}.txt"
  # Inside the JavaScript a path would hide in base64, so the WebAssembly is looked at before.
  if grep -a -q -E "$work|$cargo_home|$sysroot" "$CARGO_TARGET_DIR/$target/wasm/cnsr.wasm"; then echo "a build path is left in cnsr" >&2; exit 1; fi
  node --check "$rude"
  exit 0
fi

cargo build --locked --release --target "$target"

out="$CIDR_RELEASE_DIR/caic-v${CIDR_RELEASE_VERSION}-$target"
install -m 0755 "$CARGO_TARGET_DIR/$target/release/caic" "$out"
# The release file must be a static binary that runs anywhere, and it must answer with the released version.
file -b "$out" | grep -q 'static' || { echo "caic is not statically linked: $(file -b "$out")" >&2; exit 1; }
[ "$(env -i "$out" --version)" = "caic $CIDR_RELEASE_VERSION" ] || { echo "caic --version does not name $CIDR_RELEASE_VERSION" >&2; exit 1; }
if grep -a -q -E "$work|$cargo_home|$sysroot" "$out"; then echo "a build path is left in caic" >&2; exit 1; fi
