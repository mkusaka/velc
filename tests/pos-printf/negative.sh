#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cp -R "$root/crates/velc-stdio/src/." "$d/"
opts=(--edition 2024 --crate-name velc_stdio --crate-type lib)
v=pos_printf.rs
cd "$d"
cp "$v" pristine
for rule in gap lane class; do
    cp pristine "$v"
    case "$rule" in
        gap) sed -i 's/mask==limit-1/mask==limit-2/' "$v" ;;
        lane) sed -i 's/else if kind==DOUBLE{4}/else if kind==DOUBLE{5}/' "$v" ;;
        class) sed -i 's/{old==UNUSED||lane(old)==lane(new)}/{old==UNUSED||lane(old)!=lane(new)}/' "$v" ;;
    esac
    ! cmp -s pristine "$v" || exit 99
    if verus "${opts[@]}" standalone.rs >"$rule.log" 2>&1; then echo "mutation accepted: $rule" >&2; exit 1; fi
    grep -Fq 'postcondition not satisfied' "$rule.log"
done
echo 'actual positional no-gap, f64/f80 lane and repeated-type mutations rejected'
