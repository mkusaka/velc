#!/usr/bin/env bash
# check.sh TARGET: the profiles of `tools/build.sh matrix` differ from the default build only where their name says so.
set -euo pipefail
target=${1:?directory with the profiles}
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
unpack() { mkdir "$out/$1"; ar x --output "$out/$1" "$target/$1/libvelc.a"; }
# A unit is cut into members, UNIT.o or UNIT-NAME.o. A member without a public name has the number of its
# section, which moves with any change of the unit. So the comparison is by unit: the names and bytes of all members.
units() { (cd "$out/$1"; sha256sum -- *.o) | awk '{ unit = $2; sub(/\.o$/, "", unit); sub(/-.*/, "", unit); print unit, $2, $1 }' | sort; }
unpack velc
code=0
# PROFILE, then the units that are its purpose, or single members where the rest of the unit must be the same
# direct: its allocator has no hook for fork, so split_unit.py leaves the default of `process` in a member of its own
# instead of a copy beside fork. The object process.o is the same: tools/build.sh compares it.
while read -r profile expected; do
    unpack "$profile"
    differs=$(comm -3 <(units velc) <(units "$profile") |
        awk -v allowed="$expected" 'BEGIN { split(allowed, a, " "); for (i in a) one[a[i]] } { print ($2 in one) ? $2 : $1 }' | sort -u | xargs)
    if [[ $differs == "$expected" ]]; then
        echo "PASS build profile $profile: only $expected differs"
    else
        echo "FAIL build profile $profile: '$differs' differs, expected '$expected'" >&2; code=1
    fi
done <<'P'
sse2 velc
avx2 velc
direct process-fork.o velc_alloc
P
exit "$code"
