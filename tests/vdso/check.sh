#!/usr/bin/env bash
set -euo pipefail
# The clocks without the system calls, with velc and with musl. See clock.c.
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
r=$(realpath "${1:-target/velc}")
m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/vdso/clock.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/static"
"$m" -pie "-Wl,--dynamic-linker,$r/libc.so" "$d/app.o" -o "$d/shared"
see() { code=0; timeout --kill-after=2 12 env -i "$d/$1" >"$d/$1.out" 2>&1 || code=$?; }
see musl
if [[ $code != 0 ]]; then
    # The machine decides, not the library.
    echo "not run tests/vdso: musl ends with $code here: $(cat "$d/musl.out")"
    exit
fi
for form in static shared; do
    see "$form"
    [[ $code == 0 ]] || { echo "$form: status $code, $(cat "$d/$form.out")" >&2; exit 1; }
done
echo 'PASS vdso: the clocks need no system call, static and shared'
