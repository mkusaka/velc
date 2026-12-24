#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
core=$(realpath "${1:?velc artifacts}"); m=$(realpath "${2:?pinned musl prefix}")
src=$(realpath "${3:?pinned SQLite amalgamation}")
(
 cd "$src"
 sha256sum -c --quiet <<'PINS'
e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8  sqlite3.c
abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea  sqlite3.h
PINS
)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -O2 -g0 -I "$src" -c "$src/sqlite3.c" -o sqlite.o
bash "$sdk" --velc-dynamic -O2 -g0 -Wall -Wextra -Werror -I "$src" -c "$root/tests/sqlite/fixture.c" -o fixture.o
nm -u sqlite.o | awk '$2=="mremap"{n++} END{exit n!=1}'
inputs=(sqlite.o fixture.o)
"$m/bin/musl-gcc" -static -no-pie "${inputs[@]}" -o ref
bash "$sdk" -Wl,-Map=velc.map "${inputs[@]}" -o velc
bash "$sdk" --velc-dynamic "${inputs[@]}" -o owned
test -z "$(nm -u velc)"
if readelf -lW velc | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW owned | grep -c NEEDED)" = 1
readelf -dW owned | grep -F 'Shared library: [libc.so]' >/dev/null
test -z "$(nm -D --undefined-only "$core/libc.so")"
grep -F 'libvelc.a(linux.o)' velc.map >/dev/null
for k in ref velc owned; do
 mkdir "$k-db"
 timeout 20 env -i LC_ALL=C TZ=UTC0 "./$k" "$out/$k-db/test.sqlite" >"$k.out" 2>"$k.err"
done
for k in velc owned; do cmp ref.out "$k.out"; cmp ref.err "$k.err"; done
cat ref.out
echo 'PASS native SQLite 3.50.4 default amalgamation: same SDK objects on pinned musl, static and owned interpreter'

# Reuse the same original default SQLite-amalgamation object, not a shell or
# a substitute engine. The workload itself sets temp_store=MEMORY.
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -I "$src" -c "$root/benches/sqlite/bench.c" -o workload.o
"$m/bin/musl-gcc" -static -no-pie sqlite.o workload.o -lm -o wref
bash "$sdk" -Wl,-Map=workload.map sqlite.o workload.o -o wnative
"$m/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$out/profile" sqlite.o workload.o -lm -o wpair
test "$(readelf -dW wpair | sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
grep -Fq 'libvelc.a(allocator.o)' workload.map
expected=$(python3 "$root/benches/sqlite/oracle.py");test "$expected" = f572b9d5fb1764a1
pair_sha=$(sha256sum wpair)
for k in wref wnative musl-pie owned-pie;do
 exe="./$k"
 if [[ $k == musl-pie || $k == owned-pie ]];then
  profile="$m/lib/libc.so";[[ $k = musl-pie ]]||profile="$core/libc.so"
  ln -sfn "$(realpath "$profile")" profile;exe=./wpair
 fi
 timeout 30 env -i LC_ALL=C TZ=UTC0 "$exe" >"$k.stdout" 2>"$k.stderr"
 test ! -s "$k.stderr";grep -Fxq "$expected" "$k.stdout"
done
test "$pair_sha" = "$(sha256sum wpair)"
echo 'PASS stock SQLite index workload: 160000 rows, 16 commits, 5000 probes, 97 groups; exact independent result static and same PIE'
