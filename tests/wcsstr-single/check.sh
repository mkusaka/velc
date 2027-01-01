#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
archive="$core/libvelc.a"
extra=()
if [[ $(uname -m) == aarch64 ]]; then
    archive="$core/libc.a"
    # The fixture's printf pulls in musl's binary128 conversions on Arm.
    extra+=("$(gcc -print-libgcc-file-name)")
fi
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/fixture.c" -o "$t/same.o"
ld -static -z noexecstack -Map "$t/ref.map" "$m/crt1.o" "$t/same.o" "$m/libc.a" "${extra[@]}" -o "$t/ref"
ld -static -z noexecstack -Map "$t/velc.map" "$core/crt1.o" "$t/same.o" "$archive" "${extra[@]}" -o "$t/velc"
providers() {
    # GNU ld on Arm records internally generated veneers as a synthetic LOAD.
    if [[ $(uname -m) == aarch64 ]]; then
        sed -n '/^LOAD linker stubs$/d; s/^LOAD //p' "$1"
    else
        sed -n 's/^LOAD //p' "$1"
    fi
}
providers "$t/ref.map" | diff -u <(printf '%s\n' "$m/crt1.o" "$t/same.o" "$m/libc.a" "${extra[@]}") -
providers "$t/velc.map" | diff -u <(printf '%s\n' "$core/crt1.o" "$t/same.o" "$archive" "${extra[@]}") -
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$t/owner" "$t/same.o" -o "$t/same-pie"
test "$(readelf -dW "$t/same-pie" |grep -c '(NEEDED).*\[libc.so\]')" = 1
distinct(){
    readelf "$@" | awk '
        $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && ($8=="wcsstr" || $8=="wcswcs"){ addr[$8]=$2 }
        END{exit length(addr)!=2 || addr["wcsstr"]==addr["wcswcs"]}'
}
distinct -Ws "$t/ref"
distinct -Ws "$t/velc"
distinct --dyn-syms -W "$m/libc.so"
distinct --dyn-syms -W "$core/libc.so"
elfsha=$(sha256sum <"$t/same-pie")
for owner in ref velc; do
    so="$m/libc.so"
    if [[ $owner == velc ]]; then so="$core/libc.so"; fi
    ln -sfn "$so" "$t/owner"
    test -z "$(nm -u "$t/$owner")"
    if readelf -lW "$t/$owner"|grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/$owner" >"$t/$owner.out"
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/same-pie" >"$t/$owner-pie.out"
    cmp "$t/ref.out" "$t/$owner.out"
    cmp "$t/ref.out" "$t/$owner-pie.out"
    test "$(sha256sum <"$t/same-pie")" = "$elfsha"
done
cat "$t/velc.out"
sha256sum "$t/same.o"
# Both NULs touch an inaccessible following page; use one object and one
# ordinary PIE for the pinned and candidate owners, as in the baseline gate.
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/short-window.c" -o "$t/guarded.o"
ld -static -z noexecstack "$m/crt1.o" "$t/guarded.o" "$m/libc.a" "${extra[@]}" -o "$t/guarded-ref"
ld -static -z noexecstack "$core/crt1.o" "$t/guarded.o" "$archive" "${extra[@]}" -o "$t/guarded-velc"
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$t/owner" "$t/guarded.o" -o "$t/guarded-pie"
for owner in ref velc; do
    so="$m/libc.so"
    if [[ $owner == velc ]]; then so="$core/libc.so"; fi
    ln -sfn "$so" "$t/owner"
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/guarded-$owner" >"$t/guarded-$owner.out"
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/guarded-pie" >"$t/guarded-$owner-pie.out"
    cmp "$t/guarded-ref.out" "$t/guarded-$owner.out"
    cmp "$t/guarded-ref.out" "$t/guarded-$owner-pie.out"
done
grep -Fxq '4160 8726240249963338384' "$t/guarded-ref.out"
echo 'PASS wcsstr/wcswcs: 4160 shorter/overlapping/absent guarded windows with equal native earliest-offset oracle'
