#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(realpath "${1:-target/velc}")
s=$(mktemp -d)
trap 'rm -rf -- "$s"' EXIT
f=tests/utmp/fixture.c
ccm=$MUSL_PREFIX/bin/musl-gcc
"$ccm" -std=c11 -D_GNU_SOURCE -O2 -fPIE -Wall -Wextra -Werror -c "$f" -o "$s/common.o"
for h in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include"; do
    for spec in 'c c11' 'c++ c++17'; do
        read -r lang std <<< "$spec"
        sdk=(cc -x "$lang" -std="$std" -Wall -Wextra -Werror -nostdinc
             -isystem "$(cc -print-file-name=include)" -isystem "$h" -fsyntax-only)
        for ext in -D_GNU_SOURCE -D_BSD_SOURCE; do
            "${sdk[@]}" -U_GNU_SOURCE "$ext" "$f"
        done
        printf '#include <utmpx.h>\nint check(void) { return sizeof(struct utmpx) == 400 && getutxent() == 0; }\n' |
            "${sdk[@]}" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -
        for sym in updwtmpx utmpxname; do
            if printf '#include <utmpx.h>\nint check(void) { return &%s != 0; }\n' "$sym" |
               "${sdk[@]}" -Wno-address -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L - >"$s/visibility" 2>&1; then
                echo "Unexpected strict utmpx declaration: $sym"; exit 1
            fi
            grep -F "$sym" "$s/visibility" >/dev/null
        done
    done
done
ld -static -z noexecstack -o "$s/native" "$d/crt1.o" "$s/common.o" "$d/libvelc.a"
ld -static -z noexecstack -o "$s/pinned" "$MUSL_PREFIX/lib/crt1.o" "$s/common.o" "$MUSL_PREFIX/lib/libc.a"
for exe in "$s/native" "$s/pinned"; do
    test -z "$(nm -u "$exe")"
    ! readelf -lW "$exe" | grep -Eq 'INTERP|DYNAMIC'
    env -i "$exe"
done
"$ccm" -pie "-Wl,--dynamic-linker,$d/libc.so" "$s/common.o" -o "$s/pie"
test "$(readelf -dW "$s/pie" | grep -c '(NEEDED)')" = 1
readelf -dW "$s/pie" | grep -F 'Shared library: [libc.so]' >/dev/null
readelf -lW "$s/pie" | grep -F "[Requesting program interpreter: $d/libc.so]" >/dev/null
! readelf -rW "$s/pie" | grep -q R_X86_64_COPY
env -i "$s/pie"
env -i "$MUSL_SO" "$s/pie"
python3 tests/utmp/symbols.py archive "$d/libvelc.a" archive "$MUSL_PREFIX/lib/libc.a" \
    dso "$d/libc.so" dso "$MUSL_SO"
sha256sum "$s/common.o"
echo 'PASS reference utmp(x): 16 ABI-only dispositions, 64 calls/owner, pinned layout and ELF aliases'
