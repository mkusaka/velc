#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
cc=("$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -fno-builtin)
"${cc[@]}" -c "$here/fixture.c" -o "$t/same.o"
"${cc[@]}" -DPINNED -c "$here/driver.c" -o "$t/ref-driver.o"
"${cc[@]}" -c "$here/driver.c" -o "$t/own-driver.o"
ld -static -z noexecstack --wrap=__fopen_rb_ca --wrap=__get_resolv_conf -Map "$t/ref.map" \
    "$m/crt1.o" "$t/same.o" "$t/ref-driver.o" "$m/libc.a" -o "$t/ref"
ld -static -z noexecstack --wrap=__velc_open_plain -Map "$t/own.map" \
    "$core/crt1.o" "$t/same.o" "$t/own-driver.o" "$core/libvelc.a" -o "$t/own"
sed -n 's/^LOAD //p' "$t/ref.map" |cmp - <(printf '%s\n' "$m/crt1.o" "$t/same.o" "$t/ref-driver.o" "$m/libc.a")
sed -n 's/^LOAD //p' "$t/own.map" |cmp - <(printf '%s\n' "$core/crt1.o" "$t/same.o" "$t/own-driver.o" "$core/libvelc.a")
# Before executing the pinned resolver, insist the object really calls
# the synthetic hosts adapter and hard-stop DNS configuration wrapper.
objdump -d --disassemble=__lookup_name "$t/ref" >"$t/owner.asm"
objdump -d "$t/ref" >"$t/ref.asm"
grep -Eq '(call|jmp).*<__wrap___fopen_rb_ca>' "$t/ref.asm"
grep -Eq '(call|jmp).*<__wrap___get_resolv_conf>' "$t/ref.asm"
if grep -Eq '(call|jmp).*<__fopen_rb_ca>' "$t/owner.asm";then exit 1;fi
if grep -Eq '(call|jmp).*<__get_resolv_conf>' "$t/owner.asm";then exit 1;fi
printf '%s\n' '192.0.2.10 primary.fixture alias.fixture' '192.0.2.20 primary.fixture alias.fixture' \
 '2001:db8::3 v6.fixture v6alias.fixture' >"$t/fixture.hosts"
for ((i=50;i<98;i++));do printf '192.0.2.%d many.fixture manyalias.fixture\n' "$i";done >>"$t/fixture.hosts"
chmod 0444 "$t/fixture.hosts"
sha256sum "$t/fixture.hosts" >"$t/hosts.sha"
for x in ref own;do
 test -z "$(nm -u "$t/$x")"
 if readelf -lW "$t/$x"|grep -Eq 'INTERP|DYNAMIC';then exit 1;fi
 timeout --kill-after=1s 12s env -i LC_ALL=C "$t/$x" "$t/fixture.hosts" >"$t/$x.out"
done
sha256sum -c --quiet "$t/hosts.sha"
cmp "$t/ref.out" "$t/own.out"
for image in "$m/libc.so" "$core/libc.so" "$t/ref" "$t/own"; do
 readelf -W $(case "$image" in *.so) echo --dyn-syms;; *) echo --syms;; esac) "$image" | awk '$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{if($8=="gethostbyname_r"){a=$2};if($8=="gethostbyname2_r"){b=$2}} END{exit !(a && b && a!=b)}'
done
for lib in "$m/libc.a" "$core/libvelc.a";do
 for name in gethostbyname_r gethostbyname2_r;do
  readelf -Ws "$lib" | awk -v name="$name" '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8==name {n++} END{exit n!=1}'
 done
done
cat "$t/own.out"
sha256sum "$t/same.o"
