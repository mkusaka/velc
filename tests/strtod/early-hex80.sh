#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
C=$(realpath "${1:-$ROOT/target/velc}"); P=${2:-}; M=$(realpath "${3:-$MUSL_PREFIX/lib}")
if [[ -n $P ]];then P=$(realpath "$P");fi
cd "$ROOT"
W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT
python3 - "$W" <<'PY'
from pathlib import Path
import json,sys
w=Path(sys.argv[1])
vals=[
    "0x1p-16544","0x1p-16545","0x1p-16546","0x1p-16547","0x1p-20000",
    "0x.1p-16542","0x10p-16550","0x0001.000p-16546","0x4p-16545","0x8p-16546",
    "0X000.ABcp-16550","0x0p-20000","0x.000p-20000","0x.1p-","0x1P+","0x1p",
    "0x1","0x1p-9999999999999999999999999","0x1.000000000000000000000001p-16546",
    "1e-20000","0x1p-16445","0x1p-1000000","0x1p-1000001",
    "0x1."+"0"*62+"1p-16546","0x1."+"0"*63+"1p-16546",
    "0x"+"0"*4090+"1p-16546","0x"+"0"*4084+"1p-16546",
    "0x."+"0"*4090+"1","0x."+"0"*4097+"1",
]
(w/'early-hex80-values.h').write_text('static const char *const hex_values[]={'+','.join(map(json.dumps,vals))+'};\n#define VALUE_COUNT '+str(len(vals))+'u\n')
(w/'values.json').write_text(json.dumps(vals))
PY
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -I"$W" -c tests/strtod/early-hex80.c -o "$W/check.o"
ld -static -z noexecstack -o "$W/ref" "$M/crt1.o" "$W/check.o" "$M/libc.a"
ld -static -z noexecstack -o "$W/next" "$C/crt1.o" "$W/check.o" "$C/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$C/libc.so" -o "$W/pair" "$C/Scrt1.o" "$W/check.o" -L"$C" -lc
[[ $(readelf -dW "$W/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
for v in ref next; do "$W/$v"|gzip -n >"$W/$v.gz"; done
"$W/pair"|cmp <(zcat "$W/next.gz") -
"$M/libc.so" "$W/pair"|cmp <(zcat "$W/ref.gz") -
if [[ -n $P ]];then
  ld -static -z noexecstack -o "$W/prior" "$P/crt1.o" "$W/check.o" "$P/libvelc.a"
  "$W/prior"|gzip -n >"$W/prior.gz"
fi
PYTHONPATH=tests/strtod python3 - "$W" <<'PY'
import gzip,json,sys
from pathlib import Path
w=Path(sys.argv[1]); vals=json.loads((w/'values.json').read_text())
old=(w/'prior.gz').exists()
checked=changed=0
for row in zip(*(gzip.open(w/(tag+'.gz'),'rt') for tag in (('ref','next','prior') if old else ('ref','next'))),strict=True):
    a,b,*p=row
    if a.startswith('rows='):
        assert all(a==r for r in row) and int(a[5:])==checked
        continue
    ra=a.strip().split(':')
    cat,run=map(int,ra[3:5])
    assert a==b,(vals[cat],a,b)
    assert tuple(ra[11:13]) == (('04','01') if run>=2*len(vals) else ('00','00'))
    checked+=1
    changed+=bool(p and p[0]!=b)
assert checked==44544
print(f'PASS early binary80 hex: {checked} raw records match pinned musl'
      +(f', {changed} records move from the prior policy' if old else ''))
PY
