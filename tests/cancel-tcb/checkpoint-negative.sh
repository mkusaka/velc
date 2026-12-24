#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for v in masked-dispatch wrong-sentinel wrong-request-word duplicate-post; do
    work=$(stage_verifier_sources "$t/$v" thread)
    p=$work/cancel_modes.rs
    case $v in
        masked-dispatch) sed -i 's/if explicit_pending(disable,pending) { Some/if pending != 0 { Some/' "$p" ;;
        wrong-sentinel) sed -i 's/Some(usize::MAX)/Some(usize::MAX-1)/' "$p" ;;
        wrong-request-word) sed -i 's/if old == 0 { Some(1) } else { None }/if old == 0 { Some(2) } else { None }/' "$p" ;;
        duplicate-post) sed -i 's/if old == 0 { Some(1) } else { None }/if old == 0 { Some(1) } else { Some(1) }/' "$p" ;;
    esac
    ! cmp -s crates/velc-thread/src/cancel_modes.rs "$p"
    if verus --compile --crate-name velc_thread --crate-type=lib --edition 2024        --emit obj -C panic=abort "$work/standalone.rs" -o "$t/$v.o" >"$t/$v.log" 2>&1; then
        echo "Verus accepted $v" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$v.log"
    grep -q 'cancel_modes.rs:' "$t/$v.log"
    test ! -f "$t/$v.o"
    echo "Verus rejected cooperative checkpoint mutation $v before emitting object"
done
