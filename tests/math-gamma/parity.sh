#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
C=$(realpath "${1:-target/velc}"); M=$(realpath "$MUSL_PREFIX/lib")
W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT
(cd "$MUSL_SRC"; sha256sum -c "$ROOT/crates/velc-gamma/REFERENCE.sha256")
cat > "$W/sdk.c" <<'SDK'
#include <math.h>
double (*gamma64)(double) = tgamma;
float (*gamma32)(float) = tgammaf;
SDK
for mode in c c++; do
  if [[ $mode == c ]]; then sdk=(cc -std=c11);else sdk=(c++ -std=c++17);fi
  for owner in pinned compat; do
    if [[ $owner == pinned ]]; then include="$MUSL_PREFIX/include";else include=abi/musl/include;fi
    "${sdk[@]}" -x "$mode" -pedantic-errors -nostdinc -isystem "$include" -fno-builtin         -c "$W/sdk.c" -o "$W/$mode-$owner.o"
  done
  cmp "$W/$mode-pinned.o" "$W/$mode-compat.o"
done
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-gamma/strict.c -o "$W/strict.o"
ld -static -z noexecstack -o "$W/ref" "$M/crt1.o" "$W/strict.o" "$M/libc.a"
ld -static -z noexecstack -o "$W/own" "$C/crt1.o" "$W/strict.o" "$C/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$C/libc.so" -o "$W/pair" "$C/Scrt1.o" "$W/strict.o" -L"$C" -lc
[[ $(readelf -dW "$W/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
for n in tgamma tgammaf;do
 for e in "$W/ref" "$W/own" "$C/libc.so" "$M/libc.so";do
  readelf -Ws "$e" | awk -v symbol="$n" '$8==symbol && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" {seen=1} END {exit !seen}'
 done
done
seed=0xd3fc7cb3924f0f35
count=120000
"$W/ref" "$seed" "$count" | gzip -n -1 > "$W/original.gz"
"$W/own" "$seed" "$count" | cmp <(gzip -dc "$W/original.gz") -
"$W/pair" "$seed" "$count" | cmp <(gzip -dc "$W/original.gz") -
"$M/libc.so" "$W/pair" "$seed" "$count" | cmp <(gzip -dc "$W/original.gz") -
test "$(gzip -dc "$W/original.gz" | wc -c)" -eq "$((4*count*32))"
echo 'PASS native gamma: 480000 raw observations each on static and same-PIE runtimes'
gzip -dc "$W/original.gz" | sha256sum
"$W/own" 0x04c85ba9e32d76d1 20000 | python3 tests/math-gamma/oracle.py
