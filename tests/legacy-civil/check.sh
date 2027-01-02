#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
c=$(realpath "$1"); m="$MUSL_PREFIX/lib"; d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -c tests/legacy-civil/fixture.c -o "$d/a.o"
link() {
    gcc -static -no-pie -nostdlib -Wl,-z,noexecstack "$1" "$d/a.o" \
        -Wl,--start-group "$2" -lgcc -lgcc_eh -Wl,--end-group -o "$3"
}
link "$m/crt1.o" "$m/libc.a" "$d/musl"
link "$c/crt1.o" "$c/libvelc.a" "$d/velc"
owns_helpers() {
    readelf -Ws "$1" | awk -v scope="$2" -v vis="$3" '
        $8=="__month_to_secs" && $3>0 && $4=="FUNC" && $5==scope && $6~vis && $7!="UND"{++m}
        $8=="__year_to_secs" && $3>0 && $4=="FUNC" && $5==scope && $6~vis && $7!="UND"{++y}
        END{exit !(m==1&&y==1)}'
}
for f in "$d/musl" "$d/velc" "$m/libc.so" "$c/libc.so"; do
    if [[ $f == *.so ]]; then
        readelf --dyn-syms -W "$f" >"$d/dynsym"
        ! grep -Eq '(__month_to_secs|__year_to_secs)$' "$d/dynsym"
        scope=LOCAL; vis=DEFAULT
    else
        scope=GLOBAL; vis="DEFAULT|HIDDEN"
        [[ -z $(nm -u "$f") ]]
    fi
    owns_helpers "$f" "$scope" "$vis"
done
if owns_helpers "$d/a.o" GLOBAL 'DEFAULT|HIDDEN'; then
    echo 'undefined calendar references were accepted as owners' >&2
    exit 1
fi
echo 'Refused undefined calendar references as owners'
for name in __month_to_secs __year_to_secs; do
    ar p "$m/libc.a" "$name.lo" >"$d/pin.o"
    readelf -Ws "$d/pin.o" | awk -v n="$name" '
        $8==n&&$3>0&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{++hits}
        END{exit hits!=1}'
done
cp "$c/civil.o" "$d/member.o"
readelf -Ws "$d/member.o" | awk '
    $8=="__month_to_secs" && $3>0&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"{++m}
    $8=="__year_to_secs" && $3>0&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"{++y}
    END{exit !(m==1&&y==1)}'
timeout 15 "$d/musl" >"$d/m"
timeout 15 "$d/velc" >"$d/v"
cmp "$d/m" "$d/v"
echo "PASS legacy civil static same-C, owned DSO-local; $(cat "$d/v")"
