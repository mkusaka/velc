#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}")
musl="$MUSL_PREFIX/lib"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cc -nostdinc -isystem "$ROOT/abi/musl/include" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c tests/lcg48/smoke.c -o "$tmp/smoke.o"
for inc in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include"; do
    for def in ISO _POSIX_C_SOURCE=200809L _XOPEN_SOURCE=700 _GNU_SOURCE _BSD_SOURCE; do
        flags=()
        [[ $def == ISO ]] || flags+=("-D$def")
        if printf '#include <stdlib.h>\nvoid *p(void){return (void *)&drand48;}\n' |
            cc -nostdinc -isystem "$inc" -std=c11 "${flags[@]}" -fsyntax-only -x c - 2>"$tmp/header.log"; then
            [[ $def != ISO && $def != _POSIX_C_SOURCE=* ]]
        else
            [[ $def == ISO || $def == _POSIX_C_SOURCE=* ]]
            grep -q drand48 "$tmp/header.log"
        fi
    done
done
ld -static -z noexecstack -o "$tmp/s-musl" "$musl/crt1.o" "$tmp/smoke.o" "$musl/libc.a"
ld -static -z noexecstack -o "$tmp/s-velc" "$core/crt1.o" "$tmp/smoke.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$tmp/pair" "$core/Scrt1.o" "$tmp/smoke.o" -L"$core" -lc
[[ $(readelf -dW "$tmp/pair" | awk '$2=="(NEEDED)" {print $NF}') == "[libc.so]" ]]
readelf -lW "$tmp/pair" | grep -F "Requesting program interpreter: $core/libc.so" >/dev/null
for elf in "$core/libc.so" "$musl/libc.so" "$tmp/s-velc" "$tmp/s-musl"; do
    args=(-Ws)
    [[ $elf != */libc.so ]] || args=(--dyn-syms -W)
    readelf "${args[@]}" "$elf" >"$tmp/elf"
    for sym in drand48 erand48 lrand48 nrand48 mrand48 jrand48 srand48 seed48 lcong48; do
        awk -v s="$sym" '$8==s && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" {n++}
            END {exit n!=1}' "$tmp/elf"
    done
done
# Link just the twelve entries and their state, without the rest of libc.
if ! ld --no-demangle -static --gc-sections -e rand -u srand -u rand_r -u drand48 -u erand48 -u lrand48 -u nrand48 \
    -u mrand48 -u jrand48 -u srand48 -u seed48 -u lcong48 "$core/velc_c.o" "$core/velc_os.o" "$core/velc_lock.o" -o "$tmp/rng" 2>"$tmp/link.log"; then
    python3 tests/partial.py "$core" <"$tmp/link.log"
    exit 1
fi
cat "$tmp/link.log" >&2
undefined=$(nm -u "$tmp/rng")
[[ -z $undefined ]]
"$tmp/s-musl" >"$tmp/reference"
"$tmp/s-velc" >"$tmp/static"
"$tmp/pair" >"$tmp/owned"
"$musl/libc.so" "$tmp/pair" >"$tmp/musl-pie"
for output in static owned musl-pie; do cmp "$tmp/reference" "$tmp/$output"; done
[[ $(wc -l <"$tmp/reference") -eq 123928 ]]
printf 'LCG48: 123928 exact rows; static, owned/musl same PIE; project SDK feature/ELF checks.\n'
