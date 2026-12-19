#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c tests/strftime-l/matrix.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/s-musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/s-velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair" | awk '$2=="(NEEDED)" {print $NF}') == '[libc.so]' ]]
readelf -lW "$d/pair" | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
env -i LC_ALL=C TZ=UTC0 "$d/s-musl" >"$d/ref"
env -i LC_ALL=C TZ=UTC0 "$d/s-velc" >"$d/native"
env -i LC_ALL=C TZ=UTC0 "$d/pair" >"$d/owned"
env -i LC_ALL=C TZ=UTC0 "$M/libc.so" "$d/pair" >"$d/pinned-pie"
for f in native owned pinned-pie;do cmp "$d/ref" "$d/$f";done
for dir in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include"; do
    for spec in c:c11 c++:c++17;do
        lang=${spec%%:*};std=${spec#*:}
        compiler=$lang; [[ $lang != c ]] || compiler=cc
        printf '#include <time.h>\nsize_t (*p)(char*,size_t,const char*,const struct tm*,locale_t)=&strftime_l;\n' |
           "$compiler" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -isystem "$dir" -Wall -Wextra -Werror -fsyntax-only -x "$lang" -
        if printf '#include <time.h>\nvoid *p=(void *)&strftime_l;\n' |
           "$compiler" -std="$std" -U_GNU_SOURCE -nostdinc -isystem "$dir" -fsyntax-only -x "$lang" - >"$d/iso" 2>&1;then
            echo 'strftime_l exposed in strict ISO mode' >&2;exit 1
        fi
        grep -q strftime_l "$d/iso"
    done
done
ar p "$core/libvelc.a" strftime.o >"$d/velc.o"
ar p "$M/libc.a" strftime.lo >"$d/musl.o"
for provider in "$d/velc.o" "$d/musl.o";do
    readelf -Ws "$provider" | awk '
        $4=="FUNC" && $5=="GLOBAL" && $6=="HIDDEN" && $8=="__strftime_l" {s=$2;a++}
        $4=="FUNC" && $5=="WEAK" && $6=="DEFAULT" && $8=="strftime_l" {t=$2;b++}
        END {exit a!=1 || b!=1 || s!=t}'
done
for provider in "$core/libc.so" "$M/libc.so";do
    readelf --dyn-syms -W "$provider" | awk '
        $4=="FUNC" && $5=="WEAK" && $6=="DEFAULT" && $8=="strftime_l" {a++}
        $8=="__strftime_l" {b++}
        END {exit a!=1 || b!=0}'
done
echo 'strftime_l: 17376 guarded locale/format cases exact in static and same PIE; POSIX C/C++ and weak/hidden ELF ABI exact'
