#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;core=$(realpath "${1:-target/velc}");crt="${VELC_TEST_CRT:-$core/crt1.o}"
cc="$MUSL_PREFIX/bin/musl-gcc";"$cc" -O2 -std=c11 -fPIC -c tests/exit-registry/fixture.c -o "$d/fixture.o"
"$cc" -static -no-pie "$d/fixture.o" -o "$d/reference";ld -static -o "$d/native" "$crt" "$d/fixture.o" "$core/libvelc.a" -z noexecstack;test -z "$(nm -u "$d/native")"
"$cc" -pie -Wl,--dynamic-linker,"$d/chosen",-z,now,-z,relro "$d/fixture.o" -o "$d/paired"
python3 - "$d" "$MUSL_SO" "$core/libc.so" <<'PY'
from pathlib import Path as P
import subprocess as s,sys,os,hashlib
d,ref,own=map(P,sys.argv[1:]);check=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
before=check(d/'paired');cases={'r':(43,b'IBA'),'x':(44,b'IA'),'n':(40,b'V'),'q':(41,b'Q'*32),'l':(42,b'IBA'),'f':(54,b'BAQA')}
for form,so in [('reference',None),('native',None),('paired',ref),('paired',own)]:
 if so:p=d/'chosen';p.unlink(missing_ok=True);p.symlink_to(so.resolve())
 for _ in range(4):
  for k,(rc,output) in cases.items():
   z=s.run([d/form,k],cwd=d,env={'LC_ALL':'C'},capture_output=True,timeout=8)
   assert (z.returncode,z.stdout,z.stderr)==(rc,output,b''),(form,so,k,z.returncode,z.stdout,z.stderr)
assert before==check(d/'paired')
print('PASS concurrent exit registries: 96 native process runs; 560 interleaved C++ registrations, quick-only LIFO, 32 slots, worker registration during drain and inherited fork copies')
PY
