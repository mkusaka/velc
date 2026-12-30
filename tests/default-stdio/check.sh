#!/usr/bin/env bash
set -euo pipefail
srcdir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$srcdir/../.." && pwd)
core=$(realpath "${1:?release artifacts}"); m=$(realpath "${2:?pinned musl}")
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
flags=()
quick=0
if grep -Fxq quick_exit "$root/abi/musl/static.txt"; then quick=1;else flags+=(-DVELC_TEST_NO_QUICK_EXIT);fi
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -O2 -Wall -Wextra -Werror "${flags[@]}" -c "$srcdir/fixture.c" -o pair.o
"$m/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=velc.map pair.o -o velc
bash "$sdk" --velc-dynamic pair.o -o owned
test -z "$(nm -u velc)"
if readelf -lW velc | grep -Eq 'INTERP|DYNAMIC';then exit 1;fi
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
grep -F 'libvelc.a(stdio-' velc.map >/dev/null
for k in ref velc owned; do
  timeout 20 env -i LC_ALL=C "./$k" fixture "$out/file-$k" >"$k.fixture" 2>"$k.fixture.err"
  for mode in extra split; do
    rc=0; timeout 20 env -i LC_ALL=C "./$k" "$mode" >"$k.$mode" 2>"$k.$mode.err" || rc=$?
    test "$rc" = 3
    grep -q '^nothing behind the newline:' "$k.$mode.err"
  done
  timeout 20 env -i LC_ALL=C "./$k" reopen "$out/reopen-$k" >"$k.reopen" 2>"$k.reopen.err"
  timeout 20 env -i LC_ALL=C "./$k" normal >"$k.normal" 2>"$k.normal.err"
  rc=0; timeout 20 env -i LC_ALL=C "./$k" immediate >"$k.immediate" 2>"$k.immediate.err" || rc=$?
  test "$rc" = 42 && test ! -s "$k.immediate"
  if ((quick)); then
    rc=0; timeout 20 env -i LC_ALL=C "./$k" quick >"$k.quick" 2>"$k.quick.err" || rc=$?
    test "$rc" = 43 && test ! -s "$k.quick" && test ! -s "$k.quick.err"
  fi
done
for k in velc owned; do
  for scenario in fixture reopen normal immediate; do
    cmp "ref.$scenario" "$k.$scenario"; cmp "ref.$scenario.err" "$k.$scenario.err"
  done
done
printf 'buffered-callback' | cmp - ref.normal
grep -Fx 'file fread read ahead 1025 1024' ref.fixture >/dev/null
echo 'PASS native default stdio fread readv: caller bytes and prefetch cursor both match'
echo 'PASS native default stdio: pipe/PTY/read ahead/capacity plus ordinary exit callback and immediate no-flush, static and owned'
if ((quick));then echo 'PASS native default stdout: quick_exit discards buffered bytes';else echo 'SKIP default stdout quick_exit: no quick_exit in this ABI profile';fi
