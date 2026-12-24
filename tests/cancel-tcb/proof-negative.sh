#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
source "$ROOT/verification/stage_sources.sh"
for mutation in inherited-mode exit-enabled; do
    work=$(stage_verifier_sources "$t/$mutation" thread)
    p=$work/cancel_state.rs
    case $mutation in
        inherited-mode) sed -i 's/{ (0,0,0) }/{ (0,1,0) }/' "$p" ;;
        exit-enabled) sed -i 's/{ (1,0) }/{ (0,0) }/' "$p" ;;
    esac
    if verus --compile --crate-name velc_thread --crate-type=lib --edition 2024 \
       --emit obj -C panic=abort "$work/standalone.rs" \
       -o "$t/$mutation.o" >"$t/$mutation.log" 2>&1; then
        echo "Verus accepted $mutation" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$mutation.log"
    test ! -f "$t/$mutation.o"
    echo "Verus rejected private cancellation TCB $mutation before emitting object"
done
