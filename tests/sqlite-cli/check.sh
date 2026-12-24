#!/usr/bin/env bash
set -euo pipefail
testdir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$testdir/../.." && pwd)
core=$(realpath "${1:?velc release}"); musl=$(realpath "${2:?pinned musl}"); src=$(realpath "${3:?pinned SQLite directory}")
(
  cd "$src"
  sha256sum -c --quiet <<'PINS'
c446ff8f3109335ce6d0731b6f7d65e57f1d1747c9bfc8b18b50db8f48cd253a  shell.c
e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8  sqlite3.c
abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea  sqlite3.h
9a91de0d5e5ccc04ec59041275c67972d6f8894f7543a10033e387b69987beb5  sqlite3ext.h
PINS
)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
for f in shell sqlite3; do
  bash "$sdk" --velc-dynamic -O2 -g0 -I "$src" -c "$src/$f.c" -o "$f.o"
done
# No history/line-editing dependency: exact default source, no HAVE_* or
# SQLITE_OMIT flags. The same two compiler objects are used four ways.
inputs=(shell.o sqlite3.o)
"$musl/bin/musl-gcc" -static -no-pie "${inputs[@]}" -o musl-static
"$musl/bin/musl-gcc" -pie -Wl,--dynamic-linker,"$musl/lib/libc.so" "${inputs[@]}" -o musl-owned
bash "$sdk" -Wl,-Map=velc-static.map "${inputs[@]}" -o velc-static
bash "$sdk" --velc-dynamic "${inputs[@]}" -o velc-owned
for k in musl-static velc-static; do
  test -z "$(nm -u "$k")"
  if readelf -lW "$k" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
done
readelf -lW musl-owned | grep -F "Requesting program interpreter: $musl/lib/libc.so]" >/dev/null
readelf -lW velc-owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in musl-owned velc-owned; do
  test "$(readelf -dW "$k" | grep -c NEEDED)" = 1
  readelf -dW "$k" | grep -F 'Shared library: [libc.so]' >/dev/null
done
test -z "$(nm -D --undefined-only "$core/libc.so")"
grep -F 'libvelc.a(linux.o)' velc-static.map >/dev/null
grep -F 'libvelc.a(stdio.o)' velc-static.map >/dev/null
for k in musl-static musl-owned velc-static velc-owned; do
  mkdir -m 700 "$k-dir"
  (
    cd "$k-dir"; mkdir -m 700 home
    printf '.print SHOULD_NOT_READ\n.quit 97\n' >home/.sqliterc
    (set -o noclobber; for db in original backup restored impbackup; do : >"$db.db"; chmod 600 "$db.db";done)
    run() { timeout 20 env -i LC_ALL=C TZ=UTC0 HOME="$PWD/home" "$out/$k" -batch -bail -init /dev/null "$1"; }
    run original.db <"$testdir/stdin.sql" >run.out 2>run.err
    run original.db <"$testdir/reopen.sql" >reopen.out 2>reopen.err
    run backup.db <"$testdir/reopen.sql" >backup.out 2>backup.err
    run restored.db <"$testdir/restore.sql" >restore.out 2>restore.err
    run impbackup.db <"$testdir/restore-backup.sql" >restore-backup.out 2>restore-backup.err
    rc=0; run original.db <"$testdir/error.sql" >error.out 2>error.err || rc=$?
    test "$rc" = 1; test ! -s error.out
    grep -F 'no such column: nonexistent_column' error.err >/dev/null
    for name in run reopen backup restore restore-backup; do
      test ! -s "$name.err"; grep -F 'quick|ok' "$name.out" >/dev/null
    done
    for db in original backup restored impbackup; do test -s "$db.db"; done
    ! grep -R -F --include='*.out' SHOULD_NOT_READ .
  )
done
for k in musl-owned velc-static velc-owned; do
  for name in run reopen backup restore restore-backup error; do
    for ext in out err; do cmp "musl-static-dir/$name.$ext" "$k-dir/$name.$ext";done
  done
  for f in dump.sql original.db backup.db restored.db impbackup.db; do
    cmp "musl-static-dir/$f" "$k-dir/$f"
  done
done
cat musl-static-dir/run.out musl-static-dir/restore-backup.out
echo 'PASS original SQLite CLI 3.50.4: six exact private invocations and byte-identical dumps/databases across four native linkages'
