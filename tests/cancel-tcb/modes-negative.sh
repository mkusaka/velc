#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for v in masked-valid old-value masked-delivery; do
    work=$(stage_verifier_sources "$t/$v" thread)
    p=$work/cancel_modes.rs
    case $v in
        masked-valid) sed -i 's/let max = if is_type { 1 } else { 2 };/let max = 1;/' "$p" ;;
        old-value) sed -i 's/Some((old as i32, request as u8))/Some((old as i32 + 1, request as u8))/' "$p" ;;
        masked-delivery) sed -i 's/{ disable == 0 \&\& pending != 0 }/{ disable != 1 \&\& pending != 0 }/' "$p" ;;
    esac
    ! cmp -s crates/velc-thread/src/cancel_modes.rs "$p"
    if verus --compile --crate-name velc_thread --crate-type=lib --edition 2024        --emit obj -C panic=abort "$work/standalone.rs" -o "$t/$v.o" >"$t/$v.log" 2>&1; then
        echo "Verus accepted $v" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$v.log"
    grep -q 'cancel_modes.rs:' "$t/$v.log"
    test ! -f "$t/$v.o"
    echo "Verus rejected private cancel mode mutation $v before emitting object"
done
