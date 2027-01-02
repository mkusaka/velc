#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
[[ $(uname -sm) == 'Linux aarch64' ]]
lib=$(realpath "${1:?Velc SDK lib directory}")
musl=$(realpath "${2:?musl prefix}")
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cd "$out"
"$musl/bin/musl-gcc" -O2 -fPIC -fno-builtin -Wall -Wextra -Werror -c "$here/compact128.c" -o check.o
for kind in velc musl; do
    prov=$lib
    if [[ $kind == musl ]]; then prov=$musl/lib; fi
    gcc -static -no-pie -nostdlib -o "$kind" "$prov/crt1.o" check.o \
        -Wl,--start-group "$prov/libc.a" -lgcc -lgcc_eh -Wl,--end-group
    ! readelf -lW "$kind" | grep -q INTERP
    env -i LC_ALL=C TZ=UTC0 "./$kind" > "$kind.static"
done
"$musl/bin/musl-gcc" -pie check.o -o pair
for kind in velc musl; do
    prov=$lib
    if [[ $kind == musl ]]; then prov=$musl/lib; fi
    env -i LC_ALL=C TZ=UTC0 "$prov/libc.so" ./pair > "$kind.pie"
done
[[ $(wc -l <musl.static) == 7200 ]]
for file in velc.static musl.pie velc.pie; do cmp musl.static "$file"; done
echo 'PASS binary128 compact decimal: 7200 value, truncation and fenv rows in each static and owned PIE run'
