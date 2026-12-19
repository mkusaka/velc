#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?optional-profile artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
bash "$here/byte-delimiter.sh" "$core" "$musl" musl-1.2.6
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$root/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/legacy-heldout.c" -o heldout.o
"$musl/bin/musl-gcc" -static -no-pie heldout.o -o ref
bash "$sdk" -Wl,-Map=own.map heldout.o -o own
bash "$sdk" --velc-dynamic heldout.o -o dyn
test -z "$(nm -u own)"
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout 10 env -i LC_ALL=C "./$k" >"$k.out"; done
test "$(wc -l <ref.out)" = 16366
cmp ref.out own.out; cmp ref.out dyn.out

# Static wrappers intercept the actual realloc calls on each implementation.
# A dynamically linked application's --wrap cannot replace the DSO's local call.
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/legacy-fault.c" -o fault.o
"$musl/bin/musl-gcc" -static -no-pie -Wl,--wrap=realloc fault.o -o ref-fault
bash "$sdk" -Wl,--wrap=realloc fault.o -o own-fault
for k in ref own; do timeout 10 env -i LC_ALL=C "./$k-fault" >"$k-fault.out"; done
cmp ref-fault.out own-fault.out
test "$(cat ref-fault.out)" = 'legacy getdelim realloc retries and committed cached prefix passed'

ar p "$core/libvelc.a" stdio.o >stdio.o
for file in stdio.o "$core/libc.so" "$musl/lib/libc.so"; do
    flags=-Ws
    if [[ $file == *.so ]]; then flags=--dyn-syms; fi
    readelf -W "$flags" "$file" | awk '
      $8=="getdelim"&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{p=$2; np++}
      $8=="__getdelim"&&$4=="FUNC"&&$5=="WEAK"&&$6=="DEFAULT"&&$7!="UND"{q=$2; nq++}
      END{exit !(np==1&&nq==1&&p==q)}'
done
echo 'PASS opt-in getdelim 1.2.6 profile: 16366 held-out rows, ELF weak alias, both allocator failure/retry controls'
