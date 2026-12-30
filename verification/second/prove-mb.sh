#!/usr/bin/env bash
# Development only: the generated crate and verifier never enter a shipped build.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
export CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=$PWD/source/target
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
stage > "$tmp/checked.rs"
"$exporter" "$shipped" two three > "$tmp/shipped-fns.rs"
same_source() {
    "$exporter" --prusti "$1" two three > "$tmp/proof-fns.rs" || return 2
    cmp -s "$tmp/shipped-fns.rs" "$tmp/proof-fns.rs"
}
same_source "$tmp/checked.rs"
echo 'PASS checked Rust matches shipped two and three'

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
check checked.rs
echo 'PASS verified both multibyte leaves'

wrong() {
    local name=$1 old=$2 new=$3
    python3 - "$name" "$old" "$new" <<'PY'
from pathlib import Path
from sys import argv

name, old, new = argv[1:]
text = Path('checked.rs').read_text()
if text.count(old) != 1:
    raise SystemExit(f'stale proof control: {name}')
Path(f'{name}.rs').write_text(text.replace(old, new))
PY
    if [[ $name == two_body ]]; then
        if same_source "$name.rs"; then
            echo 'source check accepted a changed annotated body' >&2
            return 1
        else
            # Exit 1 is a difference; an exporter/IO failure is not a control.
            [[ $? == 1 ]]
        fi
        echo 'PASS annotated source comparison refused the changed body'
    fi
    if check "$name.rs" > "$name.log" 2>&1; then
        echo "wrong version passed: $name" >&2
        return 1
    fi
    cat "$name.log"
    local line
    line=$(awk -v fn="${name%_*}" '
        /^#\[prusti_contracts::ensures\(/ { post = NR }
        $1 == "fn" && $2 == fn { print post; exit }
    ' "$name.rs")
    [[ -n $line ]]
    awk -v span="$name.rs:$line:" '
        /^error: \[Prusti: verification error\] postcondition might not hold/ { post = 1; next }
        post { if ($1 == "-->" && index($2, span) == 1) found = 1; post = 0 }
        END { exit !found }
    ' "$name.log"
    echo "PASS proof refused at its postcondition: $name"
}
wrong two_body 'b<=191' 'b<191'
wrong two_spec '64 * (a % 32)' '65 * (a % 32)'
wrong three_body 'v>=0x800' 'v>0x800'
wrong three_spec '4096 * (a % 16)' '4097 * (a % 16)'
