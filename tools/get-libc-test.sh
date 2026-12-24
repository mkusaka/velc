#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
refs=${VELC_REFS:-"$root/.refs"}
rev=18e28496adee3d84fefdda6efcb9c5b8996a2398
mkdir -p "$refs"
if [[ ! -e "$refs/libc-test" ]]; then
    staged=$(mktemp -d "$refs/.libc-test.XXXXXXXX")
    trap 'rm -rf -- "$staged"' EXIT
    git -C "$staged" init --quiet
    git -C "$staged" fetch --quiet --depth=1 https://github.com/bytecodealliance/libc-test.git "$rev"
    git -C "$staged" checkout --quiet --detach FETCH_HEAD
    test "$(git -C "$staged" rev-parse HEAD)" = "$rev"
    mv -Tn "$staged" "$refs/libc-test"
fi
test "$(git -C "$refs/libc-test" rev-parse HEAD)" = "$rev"
git -C "$refs/libc-test" diff --quiet HEAD --
