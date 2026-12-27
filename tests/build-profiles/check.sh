#!/usr/bin/env bash
# check.sh TARGET: the profiles of `tools/build.sh matrix` differ from the default build only where their name says so.
set -euo pipefail
target=${1:?directory with the profiles}
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
unpack() { mkdir "$out/$1"; ar x --output "$out/$1" "$target/$1/libvelc.a"; }
unpack velc
code=0
# PROFILE, then the members that are its purpose
while read -r profile expected; do
    unpack "$profile"
    diff <(ls "$out/velc") <(ls "$out/$profile")
    differs=$(for member in "$out/velc"/*; do cmp -s "$member" "$out/$profile/${member##*/}" || echo "${member##*/}"; done | xargs)
    if [[ $differs == "$expected" ]]; then
        echo "PASS build profile $profile: only $expected differs"
    else
        echo "FAIL build profile $profile: '$differs' differs, expected '$expected'" >&2; code=1
    fi
done <<'P'
sse2 velc.o
avx2 velc.o
direct allocator.o
P
exit "$code"
