#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "$1"); m="$MUSL_PREFIX/lib"; d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
symbol(){
  readelf -Ws "$1" | awk -v symbol="$2" -v kind="$3" -v vis="$4" '
    $8==symbol && $3>0 && $4=="FUNC" && $5==kind && $6~vis && $7!="UND"{++found}
    END{exit found!=1}'
}
for name in mo weak dconly strong; do
 var=(); src=domain
 case "$name" in mo) src=mo;; dconly) var=(-DDCONLY);; strong) var=(-DSTRONG);; esac
 "$MUSL_PREFIX/bin/musl-gcc" -O2 -fPIE -std=c11 -Wall -Wextra -Werror "${var[@]}" -c "tests/gettext-legacy/$src.c" -o "$d/a.o"
 ld -static -z noexecstack "$m/crt1.o" "$d/a.o" "$m/libc.a" -o "$d/pin"
 ld -static -z noexecstack "$core/crt1.o" "$d/a.o" "$core/libvelc.a" -o "$d/velc"
 for arm in pin velc;do
    [[ -z $(nm -u "$d/$arm") ]]
    case "$name" in
      mo) symbol "$d/$arm" __mo_lookup GLOBAL 'DEFAULT|HIDDEN';;
      weak|dconly) symbol "$d/$arm" __gettextdomain WEAK HIDDEN;;
      strong) symbol "$d/$arm" __gettextdomain GLOBAL HIDDEN;;
    esac
    timeout 10 env -i LC_ALL=C "$d/$arm" >"$d/$arm.log"
 done
 cmp "$d/pin.log" "$d/velc.log"
done
for arm in pin velc;do
  if [[ $arm == pin ]];then so="$m/libc.so"; archive="$m/libc.a"; mo=__mo_lookup.lo; weak=dcngettext.lo; strong=textdomain.lo
  else so="$core/libc.so"; archive="$core/libvelc-units.a"; mo=velc_c.o;weak=cat.o;strong=textdomain.o;fi
  ar p "$archive" "$mo" >"$d/mo.o"; symbol "$d/mo.o" __mo_lookup GLOBAL DEFAULT
  ar p "$archive" "$weak" >"$d/weak.o"; symbol "$d/weak.o" __gettextdomain WEAK HIDDEN
  ar p "$archive" "$strong" >"$d/strong.o"; symbol "$d/strong.o" __gettextdomain GLOBAL DEFAULT
  symbol "$so" __mo_lookup LOCAL DEFAULT; symbol "$so" __gettextdomain LOCAL DEFAULT
  readelf --dyn-syms -W "$so" >"$d/dyn"
  ! grep -Eq '(__mo_lookup|__gettextdomain)$' "$d/dyn"
done
echo 'PASS same-C internal gettext catalog and real weak/strong archive pulls, DSO-local, C locale/no files'
