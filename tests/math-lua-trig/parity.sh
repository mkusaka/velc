#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-lua-trig}
mkdir -p "$parent"
t=$(mktemp -d "$parent/run-XXXXXXXX"); t=$(realpath "$t")
trap 'rm -rf -- "$t"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
for group in tan inverse; do
    expected=1224896
    names=(tan)
    if [[ $group == inverse ]]; then expected=2454016; names=(asin acos); fi
    "$cc" -std=c11 -DSTATIC_RAW -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "tests/math-lua-trig/$group.c" -o "$t/strict.o"
    "$cc" -static -no-pie "$t/strict.o" -o "$t/musl-static"
    ld -static -z noexecstack -Map "$t/static.map" "$c/crt1.o" "$t/strict.o" "$c/libvelc.a" -o "$t/velc-static"
    [[ -z $(nm -u "$t/velc-static") ]]
    ! readelf -lW "$t/velc-static" |grep -q INTERP
    for name in "${names[@]}"; do
        nm "$t/velc-static" | grep -E " [Tt] $name\$" >/dev/null
        nm -D --defined-only "$c/libc.so" | grep -E " [Tt] $name\$" >/dev/null
    done
    "$cc" -pie -Wl,--dynamic-linker,"$t/provider" "$t/strict.o" -o "$t/same-pie"
    readelf -lW "$t/same-pie" |grep -F "Requesting program interpreter: $t/provider" >/dev/null
    timeout 45 "$t/musl-static" >"$t/ref"
    test "$(wc -c <"$t/ref")" -eq "$((expected*24))"
    timeout 45 "$t/velc-static" >"$t/observed"
    cmp "$t/ref" "$t/observed"
    for provider in "$MUSL_SO" "$c/libc.so"; do
        ln -sfn "$provider" "$t/provider"
        timeout 45 "$t/same-pie" >"$t/observed"
        cmp "$t/ref" "$t/observed"
    done
    echo "PASS Lua trig $group: $expected raw comparisons each on static and same-PIE native runtimes"
    sha256sum "$t/ref"
done
