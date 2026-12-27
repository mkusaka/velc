#!/usr/bin/env bash
# check.sh ARTIFACTS MUSL [NAME...]: one object of each program, linked with musl and with velc, static and dynamic, prints the same.
# On AArch64 tests/aarch64/project/run.py does this.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
VELC_OUT=$(realpath "${1:?velc artifacts}"); musl=$(realpath "${2:?pinned musl prefix}")
export VELC_OUT
shift 2
if (($# == 0)); then set -- "$here"/*.c; set -- "${@##*/}"; set -- "${@%.c}"; fi
sdk=$here/../../tools/velc-cc
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cd "$out"
code=0
for name; do
    bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$here/$name.c" -o "$name.o"
    "$musl/bin/musl-gcc" -static -no-pie "$name.o" -o "$name.musl"
    bash "$sdk" "$name.o" -o "$name.static"
    bash "$sdk" --velc-dynamic "$name.o" -o "$name.dynamic"
    timeout 60 env -i "./$name.musl" >"$name.expected"
    for mode in static dynamic; do
        if timeout 60 env -i "./$name.$mode" >"$name.found" && cmp -s "$name.expected" "$name.found"; then
            echo "PASS $name $mode: as musl"
        else
            echo "FAIL $name $mode"; diff "$name.expected" "$name.found" | head -n 20; code=1
        fi
    done
done
exit "$code"
