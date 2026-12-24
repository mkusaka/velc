#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cp -R "$root/crates/velc-stdio/src/." "$d/"
opts=(--edition 2024 --crate-name velc_stdio --crate-type lib)
v=narrow_wide.rs
cd "$d"
cp "$v" pristine
for rule in precision ascii; do
    cp pristine "$v"
    case "$rule" in
        precision) sed -i 's/if limit-bytes<n/if limit-bytes<=n/' "$v" ;;
        ascii) sed -i 's/if 0<=c \&\& c<128/if 0<=c \&\& c<127/' "$v" ;;
    esac
    ! cmp -s pristine "$v" || exit 99
    if verus "${opts[@]}" standalone.rs >"$rule.log" 2>&1; then echo "mutation accepted: $rule" >&2; exit 1; fi
    grep -Fq 'postcondition not satisfied' "$rule.log"
done
echo 'actual narrow-wide precision and ASCII route mutations rejected'
