#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for mutation in threshold offset; do
    mkdir "$t/$mutation"
    cp crates/velc-net/src/*.rs "$t/$mutation/"
    sed -i "s|\.\./\.\./velc-caller|$ROOT/crates/velc-caller|" "$t/$mutation/standalone.rs"
    p=$t/$mutation/ether_checked.rs
    case $mutation in
        threshold) sed -i 's/if n <= 255 { Some/if n <= 254 { Some/' "$p" ;;
        offset) sed -i 's/Some(3 \* i)/Some(2 * i)/' "$p" ;;
    esac
    if verus --compile --crate-name velc_net --crate-type=lib --edition 2024 \
       --emit obj -C panic=abort "$t/$mutation/standalone.rs" \
       -o "$t/$mutation.o" >"$t/$mutation.log" 2>&1; then
        echo "Verus accepted $mutation" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$mutation.log"
    test ! -f "$t/$mutation.o"
    echo "Verus rejected mutated Ethernet $mutation before emitting object"
done
