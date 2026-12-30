#!/usr/bin/env bash
# Development only: the generated crate and verifier never enter a shipped build.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$PWD/source/target
cargo test --quiet --locked --manifest-path source/Cargo.toml
cargo build --quiet --locked --manifest-path source/Cargo.toml
exporter=$CARGO_TARGET_DIR/debug/velc-second-source
shipped=../../crates/velc-mb/src/lib.rs
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
stage() {
    printf '#![no_std]\n#![forbid(unsafe_code)]\n'
    for name in two three; do
        cat "mb-$name.attrs"
        "$exporter" "$shipped" "$name"
    done
}
if [[ ${1:-} == decode ]]; then
    # The sole trusted Prusti contract is proved from this same Rust source by
    # Aeneas/Lean. Failure of the theorem or either control stops this run.
    marker_source=$(sha256sum "$shipped")
    bash prove-marker.sh
    printf '%s\n' "$marker_source" | sha256sum --check
    python3 stage-decode.py "$exporter" "$shipped" "$tmp/decode.rs"
else
    stage > "$tmp/checked.rs"
    "$exporter" "$shipped" two three > "$tmp/shipped-fns.rs"
    "$exporter" --prusti "$tmp/checked.rs" two three > "$tmp/proof-fns.rs"
    cmp "$tmp/shipped-fns.rs" "$tmp/proof-fns.rs"
    echo 'PASS checked Rust matches shipped two and three'
fi

cd "$tmp"
archive=prusti-release-ubuntu-latest.zip
curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 \
    "https://github.com/prusti/prusti/releases/download/v-2026-11-27-1309/$archive" -o "$archive"
printf '%s  %s\n' a76ae301b8184cfaf01e76f36cca858fc45bffa97f7eb22da84061242c104af4 "$archive" | sha256sum --check
unzip -q "$archive" -d prusti
export JAVA_HOME=${JAVA_HOME_17_X64:-${JAVA_HOME:?}}
compiler=$PWD/prusti/prusti-rustc
rustup toolchain install nightly-2026-08-15 --profile minimal --component rustc-dev --no-self-update
export PRUSTI_CHECK_OVERFLOWS=true
check() {
    "$compiler" --edition=2024 --crate-type=lib --crate-name=second_mb -A dead_code "$1"
}
if [[ ${1:-} == decode ]]; then
    export PRUSTI_ENCODE_BITVECTORS=true
    check decode.rs
    echo 'PASS decoder bounds and status contracts, using the Lean-checked pack contract'
    mv decode.rs checked.rs
else
    check checked.rs
    echo 'PASS verified both multibyte leaves'
fi

wrong() {
    local name=$1 old=$2 new=$3 anchor=${4:-} condition=${5:-postcondition}
    python3 - "$name" "$old" "$new" <<'PY'
from pathlib import Path
from sys import argv

name, old, new = argv[1:]
text = Path('checked.rs').read_text()
if text.count(old) != 1:
    raise SystemExit(f'stale proof control: {name}')
Path(f'{name}.rs').write_text(text.replace(old, new))
PY
    if check "$name.rs" > "$name.log" 2>&1; then
        echo "wrong version passed: $name" >&2
        return 1
    fi
    cat "$name.log"
    if [[ -n $anchor ]]; then
        local line
        line=$(awk -v clause="$anchor" 'index($0, clause) == 1 { print NR }' "$name.rs")
        [[ $line =~ ^[0-9]+$ ]]
        awk -v span="$name.rs:$line:" -v condition="$condition" '
            index($0, "error: [Prusti: verification error] " condition " might not hold") == 1 { post = 1; next }
            post { if ($1 == "-->" && index($2, span) == 1) found = 1; post = 0 }
            END { exit !found }
        ' "$name.log"
    else
        grep -Ei 'Prusti: verification error.*postcondition' "$name.log"
    fi
    echo "PASS proof refused: $name"
}
if [[ ${1:-} == decode ]]; then
    wrong decode_body $'if n==0 {\n        return (MORE,0);' $'if n==0 {\n        return (MORE,1);' '#[prusti_contracts::ensures(result.0 == MORE'
    wrong decode_spec 'result.0 <= 4' 'result.0 <= 2' '#[prusti_contracts::ensures(result.0 < MORE'
    wrong decode_read 'let c=src.item(i);' 'let c=src.item(n);' '        let c=src.item(n);' precondition
else
    wrong two_body 'b<=191' 'b<191'
    wrong two_spec '64 * (a % 32)' '65 * (a % 32)'
    wrong three_body 'v>=0x800' 'v>0x800'
    wrong three_spec '4096 * (a % 16)' '4097 * (a % 16)'
fi
