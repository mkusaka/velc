#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for mutation in reservation callback; do
    mkdir "$t/$mutation"
    cp -r crates/velc-{arch,dirfd,lock} "$t/$mutation/"
    p=$t/$mutation/velc-dirfd/src/scan.rs
    case $mutation in
        reservation) sed -i 's/s.capacity = cap;/s.capacity = cap; s.count = cap;/' "$p" ;;
        callback) sed -i 's/{ callback != 0 }/{ callback > 0 }/' "$p" ;;
    esac
    if verus --compile --crate-name velc_dirfd --crate-type=lib --edition 2024 \
       --emit obj -C panic=abort "$t/$mutation/velc-dirfd/src/standalone.rs" \
       -o "$t/$mutation.o" >"$t/$mutation.log" 2>&1; then
        echo "Verus accepted $mutation" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$mutation.log"
    test ! -f "$t/$mutation.o"
    echo "Verus rejected mutated scandir $mutation before emitting object"
done
