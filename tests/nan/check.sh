#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c tests/nan/matrix.c -o "$d/input.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/input.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/input.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/input.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
readelf -lW "$d/pair" | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for provider in "$core/libc.so" "$M/libc.so" "$d/musl" "$d/velc";do
    readelf --dyn-syms -W "$provider" >"$d/names"
    [[ $provider == */libc.so ]] || readelf -Ws "$provider" >"$d/names"
    for fn in nan nanf nanl;do
        awk -v fn="$fn" '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8==fn{n++} END{exit n!=1}' "$d/names"
    done
done
env -i LC_ALL=C "$d/musl" >"$d/ref";env -i LC_ALL=C "$d/velc" >"$d/native"
env -i LC_ALL=C "$d/pair" >"$d/owned";env -i LC_ALL=C "$M/libc.so" "$d/pair" >"$d/pinned-pie"
for output in native owned pinned-pie;do cmp "$d/ref" "$d/$output";done
test "$(wc -l <"$d/ref")" -eq 240
for include in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include";do
    for kind in c:c11 c++:c++17;do
        lang=${kind%%:*};std=${kind#*:};compiler=$lang;[[ $lang != c ]] || compiler=cc
        printf '#include <math.h>\ndouble (*a)(const char*)=nan;\nfloat (*b)(const char*)=nanf;\nlong double (*c)(const char*)=nanl;\n' |
            "$compiler" -std="$std" -nostdinc -isystem "$include" -Wall -Wextra -Werror -fsyntax-only -x "$lang" -
    done
done
printf 'NaN: 240 exact rows, 720 calls per runtime; canonical IEEE/x87 bits, preserved errno/fenv, static and same real PIE\n'
