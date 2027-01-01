#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
C=$(realpath "${1:-target/velc}"); P=${2:-}; M=$(realpath "${3:-$MUSL_PREFIX/lib}")
if [[ -n $P ]];then P=$(realpath "$P");fi
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
for suite in s64-divisor s64-divisor-stack;do
 cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/"$suite".c -o "$W/check.o"
 tags=(ref next)
 if [[ $suite == s64-divisor && -n $P ]];then tags+=(old);fi
 for tag in "${tags[@]}"; do
   case $tag in ref) lib=$M;;next) lib=$C;; *) lib=$P;;esac
   [[ $suite != s64-divisor-stack || $tag != old ]] || continue
   archive=libvelc.a; [[ $tag != ref ]] || archive=libc.a
   ld -static -z noexecstack -o "$W/$tag" "$lib/crt1.o" "$W/check.o" "$lib/$archive"
   "$W/$tag"|gzip -n >"$W/$tag.gz"
 done
 ld -pie -z noexecstack --dynamic-linker "$C/libc.so" -o "$W/pair" "$C/Scrt1.o" "$W/check.o" -L"$C" -lc
 [[ $(readelf -dW "$W/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
 "$W/pair"|cmp <(zcat "$W/next.gz") -
 "$M/libc.so" "$W/pair"|cmp <(zcat "$W/ref.gz") -
 if [[ $suite == s64-divisor-stack ]]; then cmp "$W/ref.gz" "$W/next.gz";zcat "$W/ref.gz";continue;fi
 PYTHONPATH=tests/strtod python3 - "$W" <<'PY'
import gzip,sys
from pathlib import Path
from itertools import zip_longest
p=Path(sys.argv[1]); old=(p/'old.gz').is_file()
x=y=fix=0
cols=['ref','next']+(['old'] if old else [])
for row in zip_longest(*(gzip.open(p/(f+'.gz'),'rt') for f in cols)):
 assert all(v is not None for v in row)
 r,c=row[:2]
 if r.startswith('rows='):
    assert all(r==v for v in row)
    continue
 assert r==c,(r,c)
 t=r.split(':'); selected=int(t[1]) in (0,2) and int(t[4])<192
 x+=selected; y+=not selected
 if old:
    assert row[2].split(':')[:8]==t[:8]
    fix+=r!=row[2]
assert x==1536 and y==3168
if old:assert fix
print(f'PASS wide divisor binary80: {x} focused and {y} other records match raw musl'
      +(f'; {fix} move from prior policy' if old else ''))
PY
done
