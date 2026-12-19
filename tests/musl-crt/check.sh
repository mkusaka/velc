#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"; obj="$t/fixture.o"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -c "$here/main.c" -o "$obj"
static(){
    local mode=$1 crt=$2 lib=$3; shift 3
    ld "$@" -z noexecstack -Map "$t/$mode.map" -o "$t/$mode" "$crt" "$obj" "$lib"
    sed -n 's/^LOAD //p' "$t/$mode.map" | cmp - <(printf '%s\n' "$crt" "$obj" "$lib")
    test -z "$(nm -u "$t/$mode")"
    if readelf -lW "$t/$mode" | grep -q INTERP; then exit 1; fi
    if readelf -dW "$t/$mode" | grep -q NEEDED; then exit 1; fi
}
static ref-static "$m/crt1.o" "$m/libc.a" -static
static pinned-velc-static "$m/crt1.o" "$core/libvelc.a" -static
static owned-static "$core/crt1.o" "$core/libvelc.a" -static
static owned-static-pie "$core/rcrt1.o" "$core/libvelc.a" -pie --no-dynamic-linker -z now -z relro -z text
pie(){
    local mode=$1 crt=$2 dso=$3
    ld -pie -z now -z relro -z text -z noexecstack --dynamic-linker "$dso" \
       -Map "$t/$mode.map" -o "$t/$mode" "$crt" "$obj" -L"$(dirname "$dso")" -lc
    sed -n 's/^LOAD //p' "$t/$mode.map" | cmp - <(printf '%s\n' "$crt" "$obj" "$dso")
    readelf -lW "$t/$mode" | grep -F "[Requesting program interpreter: $dso]" >/dev/null
    test "$(readelf -dW "$t/$mode" | grep -c NEEDED)" = 1
}
pie ref-pie "$m/Scrt1.o" "$m/libc.so"
pie pinned-velc-pie "$m/Scrt1.o" "$core/libc.so"
pie owned-pie "$core/Scrt1.o" "$core/libc.so"
printf '%s\n' init ctor main atexit dtor fini >"$t/expected"
for mode in ref-static pinned-velc-static owned-static owned-static-pie ref-pie pinned-velc-pie owned-pie; do
    status=0
    timeout --kill-after=1s 8s env -i LC_ALL=C VELC_STARTUP_TEST=owned "$t/$mode" one two >"$t/$mode.stdout" 2>"$t/$mode.stderr" || status=$?
    if [[ $status != 23 ]]; then
       cat "$t/$mode.stdout" "$t/$mode.stderr" >&2
       echo "$mode: exit $status, expected 23" >&2
       exit 1
    fi
    test ! -s "$t/$mode.stderr"; cmp "$t/expected" "$t/$mode.stdout"
    echo "PASS $mode"
done
sha256sum "$m/crt1.o" "$m/Scrt1.o" "$obj"
