#!/usr/bin/env bash
# Optional diagnostic for a known scope gap, not a permanent required behavior.
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
rcrt="$m/rcrt1.o"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -c "$here/main.c" -o "$t/shared.o"
for owner in reference candidate; do
    lib="$m/libc.a"; if [[ $owner == candidate ]]; then lib="$core/libvelc.a"; fi
    ld -pie --no-dynamic-linker -z now -z relro -z text -z noexecstack -Map "$t/$owner.map" \
        -o "$t/$owner" "$rcrt" "$t/shared.o" "$lib"
    sed -n 's/^LOAD //p' "$t/$owner.map" | cmp - <(printf '%s\n' "$rcrt" "$t/shared.o" "$lib")
    readelf -hW "$t/$owner" | grep -E 'Type:.*DYN' >/dev/null
    readelf -lW "$t/$owner" | grep -F GNU_RELRO >/dev/null
    test -z "$(nm -u "$t/$owner")"
    if readelf -lW "$t/$owner" | grep -q INTERP; then exit 1; fi
    if readelf -dW "$t/$owner" | grep -q NEEDED; then exit 1; fi
    status=0
    timeout --kill-after=1s 8s env -i LC_ALL=C VELC_STARTUP_TEST=owned "$t/$owner" one two >"$t/$owner.out" 2>"$t/$owner.err" || status=$?
    printf '%s\n' "$status" >"$t/$owner.status"
    test ! -s "$t/$owner.err"
done
printf '%s\n' init ctor main atexit dtor fini | cmp - "$t/reference.out"
test "$(cat "$t/reference.status")" = 23
if [[ $(cat "$t/candidate.status") == 23 ]] && cmp -s "$t/reference.out" "$t/candidate.out"; then
    echo 'Candidate now reaches exact fixture output; audit relocation ownership before updating scope.'
    exit 1
fi
test "$(cat "$t/candidate.status")" = 127
test ! -s "$t/candidate.out"
echo 'Known gap: pinned original rcrt1 reference succeeds; candidate rejects conventional static PIE startup before init.'
sha256sum "$rcrt" "$t/shared.o"
