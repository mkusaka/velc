#!/usr/bin/env bash
# Cold Aeneas/Lean experiment; keep out of the routine Prusti job.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
here=$PWD
shipped=../../crates/velc-mb/src/lib.rs
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$PWD/source/target
cargo build --quiet --locked --manifest-path source/Cargo.toml
exporter=$CARGO_TARGET_DIR/debug/velc-second-source
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/rust/src" "$tmp/aeneas" "$tmp/lean"
items=(Pending tag length_tag pack)
"$exporter" "$shipped" "${items[@]}" > "$tmp/original.rs"
{ printf '#![no_std]\n#![forbid(unsafe_code)]\n'; cat "$tmp/original.rs"; } > "$tmp/rust/src/lib.rs"
"$exporter" "$tmp/rust/src/lib.rs" "${items[@]}" > "$tmp/input.rs"
cmp "$tmp/original.rs" "$tmp/input.rs"
printf '[package]\nname = "second_marker"\nversion = "0.0.0"\nedition = "2024"\n' > "$tmp/rust/Cargo.toml"
cd "$tmp"
fetch() {
    curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 "$1" -o "$3"
    printf '%s  %s\n' "$2" "$3" | sha256sum --check
}
fetch https://github.com/AeneasVerif/aeneas/releases/download/nightly-2026.12.30-f06cd91/aeneas-linux-x86_64.tar.gz \
    5039f442ff240f65292db8ffa988defba39cd82ebdbc8c4be488c82816339c08 aeneas.tgz
fetch https://github.com/leanprover/lean4/releases/download/v4.38.0-rc2/lean-4.38.0-rc2-linux.tar.zst \
    b812fbdacc61221f732a61f451e5a67a334e271a634272d4fca2f537a2e4f84a lean.tar.zst
tar xzf aeneas.tgz -C aeneas
tar xf lean.tar.zst -C lean --strip-components=1
export PATH="$tmp/lean/bin:$PATH"
backend=$tmp/aeneas/backends/lean
[[ $(<"$backend/lean-toolchain") == leanprover/lean4:v4.38.0-rc2 ]]
(cd "$backend"; lake exe cache get)
unset CARGO_TARGET_DIR
translate() {
    (cd rust; "$tmp/aeneas/charon" cargo --preset=aeneas --dest-file="$tmp/second_marker.llbc")
    aeneas/aeneas -backend lean second_marker.llbc
    if grep -nw sorry SecondMarker.lean; then return 1; fi
    cat SecondMarker.lean
    (cd "$backend"; lake env lean --root="$tmp" -o "$tmp/SecondMarker.olean" "$tmp/SecondMarker.lean")
}
prove() {
    (cd "$backend"; lake env sh -c 'export LEAN_PATH="$1:$LEAN_PATH"; exec lean -DwarningAsError=true --root="$1" "$2"' _ "$tmp" "$1")
}
wrong() {
    if prove "$1" > wrong.log 2>&1; then
        echo "accepted wrong meaning: $1" >&2
        return 1
    fi
    cat wrong.log
    grep -F 'error: unsolved goals' wrong.log
    grep -Fxq '⊢ False' wrong.log
    echo "PASS Lean rejected a false marker obligation: ${1##*/}"
}
translate
cp "$here/mb-marker.lean" Check.lean
prove "$tmp/Check.lean" | tee axioms.log
# Permit only Lean's standard foundations in the proved theorem.
for theorem in packed_marker packed_value; do
    grep -Ex "'$theorem' (does not depend on any axioms|depends on axioms: \[([[:space:]]*(propext|Quot\.sound|Classical\.choice),?)*\])" axioms.log
done
python3 - <<'PY'
from pathlib import Path
p = Path('Check.lean')
s = p.read_text()
assert s.count('w.bv.getLsbD 31 = true') == 1
Path('WrongSpec.lean').write_text(s.replace('w.bv.getLsbD 31 = true', 'w.bv.getLsbD 31 = false'))
PY
wrong "$tmp/WrongSpec.lean"
python3 - <<'PY'
from pathlib import Path
p = Path('rust/src/lib.rs')
s = p.read_text()
assert s.count('let w=c|n|v;') == 1
p.write_text(s.replace('let w=c|n|v;', 'let w=(c|n|v)&0x7fffffff;'))
PY
translate
wrong "$tmp/Check.lean"
