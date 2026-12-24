#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for mutation in test-mode signed-length; do
    mkdir "$t/$mutation"
    cp crates/velc-linux/src/*.rs "$t/$mutation/"
    p=$t/$mutation/locks.rs
    case $mutation in
        test-mode) sed -i 's/3 => (5,0)/3 => (5,1)/' "$p" ;;
        signed-length) sed -i 's/start: 0, len, pid:/start: 0, len: if len < 0 { 0 } else { len }, pid:/' "$p" ;;
    esac
    if verus --compile --crate-name velc_linux --crate-type=lib --edition 2024 \
       --emit obj -C panic=abort "$t/$mutation/standalone.rs" \
       -o "$t/$mutation.o" >"$t/$mutation.log" 2>&1; then
        echo "Verus accepted $mutation" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$mutation.log"
    test ! -f "$t/$mutation.o"
    echo "Verus rejected mutated lockf $mutation before emitting object"
done
