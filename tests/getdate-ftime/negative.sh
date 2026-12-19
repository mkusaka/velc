#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for kind in consumed oom millis;do
    crate=strptime
    case "$kind" in
        consumed) pattern='s/Some(n)=>n==size/Some(n)=>n<=size/' ;;
        oom) pattern='s/^    if !path {Some(1)} else if !opened {Some(if enomem {6}else{2})}/    if !path {Some(1)} else if !opened {Some(if enomem {2}else{6})}/' ;;
        millis) crate=cpuclock;pattern='s/Some((n\/1000000) as u16)/Some((n\/2000000) as u16)/' ;;
    esac
    src="crates/velc-$crate/src/standalone.rs"
    sed "$pattern" "$src" >"$d/$kind.rs"
    if cmp -s "$src" "$d/$kind.rs";then exit 1;fi
    if verus --crate-type lib --edition 2024 "$d/$kind.rs" >"$d/$kind.log" 2>&1;then
        echo "mutant verified: $kind" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/$kind.log" || { cat "$d/$kind.log" >&2;exit 1; }
done
echo 'getdate/ftime: partial-match, swapped open error and incorrect millisecond division mutants rejected'
