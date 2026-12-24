#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
cc=${CC:-cc}
ar p "$elf/libvelc.a" stdio.o >member.o
cmp member.o "$elf/stdio.o"
for t in decimal-test decimal-stack; do
  "$cc" -std=c11 -D_GNU_SOURCE -I"$M/include" -Wall -Wextra -Werror -fno-builtin -O2 -fPIE -c "$here/$t.c" -o "$t.o"
  ld -static -z noexecstack -Map="$t.map" -o "$t-velc" "$elf/crt1.o" "$t.o" "$elf/libvelc.a"
  ld -static -z noexecstack -o "$t-musl" "$M/lib/crt1.o" "$t.o" "$M/lib/libc.a"
  test -z "$(nm -u "$t-velc")"
  test -z "$(readelf -lW "$t-velc" |grep -E 'INTERP|DYNAMIC' || :)"
  grep -q 'libvelc.a(stdio.o)' "$t.map"
  ld -pie --dynamic-linker "$elf/libc.so" -o "$t-pie" "$elf/Scrt1.o" "$t.o" -L"$elf" -lc
  test "$(readelf -dW "$t-pie" |grep -c NEEDED)" = 1
  readelf -dW "$t-pie" |grep -F 'Shared library: [libc.so]' >/dev/null
  readelf -lW "$t-pie" |grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
  pids=()
  for p in musl velc pie; do env -i TZ=UTC0 LC_ALL=C "./$t-$p" >"$t-$p.txt" & pids+=("$!"); done
  for pid in "${pids[@]}"; do wait "$pid"; done
  cmp "$t-musl.txt" "$t-velc.txt"
  cmp "$t-musl.txt" "$t-pie.txt"
done
test "$(wc -l <decimal-test-musl.txt)" = 46080
test "$(wc -l <decimal-stack-musl.txt)" = 308
echo 'Binary80 decimal 46,080 exact rows; 308 extended-precision guarded 16 KiB stack cases; static, owned PIE and pinned musl'
