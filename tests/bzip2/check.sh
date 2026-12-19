#!/usr/bin/env bash
set -euo pipefail
testdir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$testdir/../.." && pwd)
core=$(realpath "${1:?velc artifacts}"); m=$(realpath "${2:?pinned musl}"); src=$(realpath "${3:?pinned bzip2 tree}")
(cd "$src"; sha256sum -c --quiet "$testdir/sources.sha256")
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
objects=()
for name in blocksort huffman crctable randtable compress decompress bzlib bzip2; do
  # The original Unix makefile's large-file flag, no feature exclusions.
  bash "$sdk" --velc-dynamic -O2 -g0 -D_FILE_OFFSET_BITS=64 -I "$src" -c "$src/$name.c" -o "$name.o"
  objects+=("$name.o")
done
"$m/bin/musl-gcc" -static -no-pie "${objects[@]}" -o musl-static
"$m/bin/musl-gcc" -pie -Wl,--dynamic-linker,"$m/lib/libc.so" "${objects[@]}" -o musl-owned
bash "$sdk" -Wl,-Map=velc.map "${objects[@]}" -o velc-static
bash "$sdk" --velc-dynamic "${objects[@]}" -o velc-owned
for k in musl-static velc-static; do
  test -z "$(nm -u "$k")"
  if readelf -lW "$k" |grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
done
readelf -lW musl-owned | grep -F "Requesting program interpreter: $m/lib/libc.so]" >/dev/null
readelf -lW velc-owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in musl-owned velc-owned; do
  test "$(readelf -dW "$k" | grep -c NEEDED)" = 1
  readelf -dW "$k" | grep -F 'Shared library: [libc.so]' >/dev/null
done
test -z "$(nm -D --undefined-only "$core/libc.so")"
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
python3 - <<'PY'
from pathlib import Path
s = 0x71ae9fb1
data = bytearray()
for i in range(1777777):
    s = (1664525*s + 1013904223) & 0xffffffff
    data.append(((s >> 24) if i % 17 < 12 else (i >> 5)) & 255)
Path("fixture.raw").write_bytes(data)
Path("small.raw").write_bytes((bytes(range(256)) + b"Native buffering\n") * 17)
PY
for k in musl-static musl-owned velc-static velc-owned; do
  mkdir -m 700 "$k-dir"
  (
    cd "$k-dir"
    ln -s ../"$k" bzip2
    cp ../fixture.raw input; cp ../small.raw small
    chmod 640 input
    TZ=UTC0 touch -t 200101010000 input
    run(){ timeout 20 env -i LC_ALL=C TZ=UTC0 ./bzip2 "$@"; }
    run -kz9 input
    cmp input ../fixture.raw
    stat -c '%a %Y' input.bz2 >file-meta
    grep -Fx '640 978307200' file-meta
    run -dkc input.bz2 >decoded
    cmp decoded ../fixture.raw
    run -c9 <input >stream.bz2
    cmp input.bz2 stream.bz2
    run -c1 <small >small.bz2
    cat stream.bz2 small.bz2 >concatenated.bz2
    run -dsc concatenated.bz2 >combined.raw
    cat input small | cmp - combined.raw
    run -t input.bz2 >valid.out 2>valid.err
    test ! -s valid.out && test ! -s valid.err
    python3 - <<'PY'
from pathlib import Path
s = Path("input.bz2").read_bytes()
assert s[:10] == b"BZh9" + bytes.fromhex("314159265359")
b = bytearray(s)
b[10] ^= 1
Path("bad-crc.bz2").write_bytes(b)
Path("truncated.bz2").write_bytes(s[:-7])
PY
    for err in truncated bad-crc; do
      rc=0
      run -t "$err.bz2" >"$err.out" 2>"$err.err" || rc=$?
      test "$rc" = 2 && test ! -s "$err.out" && test -s "$err.err"
    done
    grep -F 'data integrity (CRC) error' bad-crc.err
    # Run the untouched upstream Makefile test recipes with the binary that
    # was already linked above; -o prevents substituting a hosted C build.
    for fixture in sample{1,2,3}.{ref,bz2} words1 words3; do ln -s "$src/$fixture" "$fixture"; done
    timeout 90 env -i LC_ALL=C TZ=UTC0 make -s -o bzip2 -f "$src/Makefile" test >upstream.out 2>upstream.err
    test ! -s upstream.err
  )
done
for k in musl-owned velc-static velc-owned; do
  for row in input.bz2 stream.bz2 small.bz2 combined.raw file-meta valid.out valid.err truncated.out truncated.err bad-crc.out bad-crc.err upstream.out upstream.err;do
    cmp "musl-static-dir/$row" "$k-dir/$row"
  done
done
echo 'PASS original bzip2 1.0.8: eight stock SDK objects, four native linkages, exact streams/files, integrity and metadata'
