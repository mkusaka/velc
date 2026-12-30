#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
version=nightly-2026-12-29
manifest=channel-rust-nightly.toml
pin=903dffc99935d1cb0a8f74c6ce312b92226ac77f92b87a5b6abf6c5d1bdc3762
export RUSTUP_DIST_SERVER=https://static.rust-lang.org
archive=$(mktemp)
log=$(mktemp)
trap 'rm -f "$archive" "$log"' EXIT
curl --fail --silent --show-error --proto '=https' --retry 2 \
    "$RUSTUP_DIST_SERVER/dist/${version#nightly-}/$manifest" -o "$archive"
printf '%s  %s\n' "$pin" "$archive" | shasum -a 256 --check
# Rustup verifies the component archives. Its local manifest is reserialized,
# so check the compiler revision rather than hashing the installed TOML.
rustup toolchain install "$version" --profile minimal --component miri,rust-src --no-self-update
rustc "+$version" --version --verbose | grep -Fx 'commit-hash: 543beefebe9b92570125380e9bdbdd8b0cf55ad1'
cargo "+$version" miri --version
export CARGO_BUILD_JOBS=4
wrong() {
    local case_name=$1 source=$2
    if MIRIFLAGS="$base" cargo "+$version" miri run --locked --target "$target" -- "$case_name" >"$log" 2>&1; then
        echo "$case_name unexpectedly passed" >&2
        exit 1
    fi
    grep -F 'error: Undefined Behavior:' "$log" | grep -E 'out-of-bounds|beyond the end' || { tail -n 60 "$log" >&2; exit 1; }
    grep -F "$source" "$log" || { tail -n 60 "$log" >&2; exit 1; }
}
base='-Zmiri-tree-borrows -Zmiri-strict-provenance -Zmiri-symbolic-alignment-check'
for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
    echo "== $target =="
    time cargo "+$version" miri setup --target "$target"
    time MIRIFLAGS="$base -Zmiri-many-seeds=0..4" cargo "+$version" miri run --locked --target "$target"
    wrong short-matches crates/velc-regex/src/room.rs
    wrong unterminated-class crates/velc-wctype/src/standalone.rs
done
