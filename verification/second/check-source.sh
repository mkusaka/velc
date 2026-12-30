#!/usr/bin/env bash
# Compare the source-only function, with its original body bytes, before proof.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
source_crate=verification/second/source
export CARGO_TARGET_DIR=$PWD/$source_crate/target
cargo build --quiet --locked --manifest-path "$source_crate/Cargo.toml"
exporter=$CARGO_TARGET_DIR/debug/velc-second-source
shipped=crates/velc-mb/src/lib.rs
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$exporter" "$shipped" two three > "$tmp/shipped.rs"
# The proof input has no libstd, no raw pointer boundary, and no Verus proof text.
{ printf '#![no_std]\n#![forbid(unsafe_code)]\n'; cat "$tmp/shipped.rs"; } > "$tmp/checked.rs"
rustc --crate-type=lib --edition=2024 -A dead_code "$tmp/checked.rs" --out-dir "$tmp"
compare() {
    "$exporter" "$1" two three > "$tmp/actual.rs" || return
    cmp -s "$tmp/shipped.rs" "$tmp/actual.rs" || { echo 'source mismatch: executable function'; return 1; }
}
compare "$tmp/checked.rs"
python3 - "$tmp/checked.rs" <<'PY'
from pathlib import Path
from sys import argv

p = Path(argv[1])
text = p.read_text()
old = "b<=191"
if text.count(old) != 1:
    raise SystemExit("stale source control")
p.write_text(text.replace(old, "b<191"))
PY
if compare "$tmp/checked.rs" > "$tmp/mismatch"; then
    echo 'source check accepted different executable text' >&2
    exit 1
fi
grep -Fx 'source mismatch: executable function' "$tmp/mismatch"
printf 'PASS source identity and wrong version: velc-mb two, three\n'
