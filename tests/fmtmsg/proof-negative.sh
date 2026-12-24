#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for v in token route merge-status; do
    work=$(stage_verifier_sources "$t/$v" stdio)
    p=$work/fmtmsg.rs
    case $v in
        token) sed -i '/^    if word(src,start,end,b"label")/s/"label"/"Label"/' "$p" ;;
        route) sed -i 's/{ (mc \& if console {512} else {256}) != 0 }/{ (mc \& if console {256} else {256}) != 0 }/' "$p" ;;
        merge-status) sed -i '/^{ if console_bad/s/-1i32/4i32/' "$p" ;;
    esac
    ! cmp -s crates/velc-stdio/src/fmtmsg.rs "$p"
    if verus --compile --crate-name velc_stdio --crate-type=lib --edition 2024        --emit obj -C panic=abort "$work/standalone.rs" -o "$t/$v.o" >"$t/$v.log" 2>&1; then
        echo "Verus accepted $v" >&2; exit 1
    fi
    grep -q 'error: postcondition not satisfied' "$t/$v.log"
    grep -q 'fmtmsg.rs:' "$t/$v.log"
    test ! -f "$t/$v.o"
    echo "Verus rejected fmtmsg $v before emitting object"
done
