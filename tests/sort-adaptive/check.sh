#!/usr/bin/env bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc";tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/sort-adaptive/fixture.c -o "$d/app.o"
"$cc" -static "$d/app.o" -o "$d/musl";ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(velc.o)' "$d/map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
python3 - "$core" "$d" "$MUSL_SO" <<'PY'
import itertools,os,subprocess,sys
from pathlib import Path
core,d,musl=map(Path,sys.argv[1:]);digests={};total=0
for provider,elf in itertools.product(('musl','velc'),('static','pie')):
 exe=d/provider if elf=='static' else d/'pair'
 if elf=='pie':
  dst=d/'provider';dst.unlink(missing_ok=True);dst.symlink_to(musl.resolve() if provider=='musl' else core/'libc.so')
 for n,w,k,r in itertools.product((24,128,1024,8192),(4,15,32),range(12),(0,1)):
  _,s,h=subprocess.check_output([str(exe),str(n),str(w),str(k),'1',str(r)],timeout=5,text=True).split()
  assert digests.setdefault((n,w,k,r),h)==h
  # On substantial arrays genuinely near ordered, require the adaptive
  # path to avoid n log n callbacks. A reference libc need not be adaptive.
  if provider=='velc' and n>=1024 and k in (0,1,3,4,5,6,7,8):assert int(s)<=3*n,(n,w,k,r,s)
  total+=1
print(f'PASS adaptive sort: {len(digests)} exact full-identity workloads on four native linkages; {total} invocations, two callback ABIs and bounded comparator checks')
PY
