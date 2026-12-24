#!/usr/bin/env bash
set -euo pipefail
ulimit -c 0
SOURCE=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
source "$SOURCE/../../tools/env.sh"
cd "$ROOT"
candidate=$(realpath "${1:-target/velc}")
upstream="${VELC_TEST_UPSTREAM:-$VELC_REFS/libc-test}"
cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
python3 - "$upstream" <<'PY'
from hashlib import sha256
from pathlib import Path
import json,sys
p=json.loads(Path("tests/upstream/source-lock-expanded.json").read_text())
for n in ("src/functional/tls_init.c","src/common/print.c","src/common/test.h"):
    assert sha256((Path(sys.argv[1])/n).read_bytes()).hexdigest()==p["files"][n],n
PY
"$cc" -O2 -fPIC -I"$upstream/src/common" -c "$upstream/src/functional/tls_init.c" -o "$d/tls_init.o"
"$cc" -O2 -fPIC -I"$upstream/src/common" -c "$upstream/src/common/print.c" -o "$d/print.o"
"$cc" -pie "-Wl,--export-dynamic,--dynamic-linker,$d/chosen" "$d/tls_init.o" "$d/print.o" -o "$d/app"
"$cc" -O2 -fPIC -Wall -Wextra -Werror -pie "-Wl,--export-dynamic,--dynamic-linker,$d/chosen" "$SOURCE/main-ie.c" -o "$d/aligned"
"$cc" -O2 -fPIC -shared "$SOURCE/plugin-ie.c" -o "$d/plugin-ie.so"
readelf -Wr "$d/app" >"$d/main.rela"
grep -Eq 'R_X86_64_TPOFF64.*tls_fix' "$d/main.rela"
grep -Eq 'R_X86_64_TPOFF64.*tls_zero' "$d/main.rela"
readelf -Wr "$d/plugin-ie.so" | grep -q R_X86_64_TPOFF64
readelf -Wr "$d/aligned" | grep -q R_X86_64_TPOFF64
for elf in "$d/app" "$d/aligned"; do
 readelf -lW "$elf" | grep -Fq "Requesting program interpreter: $d/chosen"
 [[ $(readelf -dW "$elf"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
done
! readelf -dW "$candidate/libc.so" | grep -q NEEDED
sha=$(sha256sum "$d/app" "$d/aligned")
for owner in musl velc; do
 if [[ $owner == musl ]]; then object="$MUSL_PREFIX/lib/libc.so"; else object="$candidate/libc.so"; fi
 ln -nsf "$(realpath "$object")" "$d/chosen"
 [[ $(realpath "$d/chosen") == $(realpath "$object") ]]
 for elf in app aligned; do
  timeout 10 env -i PATH=/usr/bin:/bin LC_ALL=C "$d/$elf" >"$d/out" 2>"$d/err"
  [[ ! -s $d/out && ! -s $d/err ]]
 done
 [[ $(sha256sum "$d/app" "$d/aligned") == "$sha" ]]
done
(cd "$d" && timeout 10 env -i PATH=/usr/bin:/bin LC_ALL=C ./aligned plugin)
"$cc" -static -no-pie "$d/tls_init.o" "$d/print.o" -o "$d/musl-static"
ld -static -z noexecstack -Map="$d/velc-static.map" "$candidate/crt1.o" "$d/tls_init.o" "$d/print.o" "$candidate/libvelc.a" -o "$d/velc-static"
grep -q 'libvelc.a(thread.o)' "$d/velc-static.map"
for x in musl-static velc-static; do
 [[ -z $(nm -u "$d/$x") ]]; ! readelf -lWd "$d/$x" | grep -Eq 'INTERP|NEEDED'
 timeout 10 env -i PATH=/usr/bin:/bin LC_ALL=C "$d/$x" >"$d/out" 2>"$d/err"
 [[ ! -s $d/out && ! -s $d/err ]]
done
echo "PASS executable IE TLS: unchanged upstream static/owned dynamic, native over-alignment, plugin IE refused"
