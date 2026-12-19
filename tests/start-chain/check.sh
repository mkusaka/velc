#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}")
cc="$MUSL_PREFIX/bin/musl-gcc";tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT;mkdir "$tmp/away"
for count in 2 3 8 9;do
 d="$tmp/chain$count";mkdir "$d"
 for ((i=count-1;i>=0;i--));do
  flags=(-DLEAF)
  if ((i+1<count));then flags=(-DCHILD=$((i+1)) -Wl,-rpath,'$ORIGIN' -L"$d" -Wl,--no-as-needed,-l:libowned$((i+1)).so);fi
  "$cc" -std=c11 -O2 -Wall -Werror -fPIC -shared -Wl,-soname,libowned$i.so,-z,now,-z,relro -DID=$i tests/start-chain/node.c "${flags[@]}" -o "$d/libowned$i.so"
 done
 "$cc" -std=c11 -O2 -Wall -Werror -fPIC -pie -DN="$count" tests/start-chain/app.c -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$tmp/owner" '-Wl,-rpath,$ORIGIN' -Wl,-rpath-link,"$d" -L"$d" -Wl,--no-as-needed,-l:libowned0.so -o "$d/app"
 python3 - "$cc" "$d" "$tmp" "$count" "$MUSL_SO" "$core/libc.so" <<'PY'
import hashlib,subprocess as sp,sys
from pathlib import Path as P
cc,d,tmp,n,reference,core=sys.argv[1:];d,tmp,ref,provider=map(P,(d,tmp,reference,core));n=int(n);app=d/'app'
ds=[d/f'libowned{i}.so' for i in range(n)]
def needs(p):return [x.split('[',1)[1].split(']',1)[0] for x in sp.check_output(['readelf','-dW',p],text=True).splitlines() if '(NEEDED)' in x]
assert needs(app)==[ds[0].name,'libc.so'] and all(needs(p)==([ds[i+1].name,'libc.so'] if i+1<n else ['libc.so']) for i,p in enumerate(ds))
def run(lib):
 t=tmp/'owner';t.unlink(missing_ok=True);t.symlink_to(lib.resolve())
 return sp.run([app,*ds],cwd=tmp/'away',env={'LC_ALL':'C'},capture_output=True,timeout=10)
wanted=bytes(97+j for j in reversed(range(n)))+b'(!)'+bytes(65+j for j in range(n));digest=lambda:hashlib.sha256(app.read_bytes()).hexdigest();h=digest()
for who,so in [('musl',ref),('velc',provider)]:
 z=run(so);want=(127,b'') if n>8 and who=='velc' else (0,wanted);assert (z.returncode,z.stdout,z.stderr)==(*want,b''),(n,who,z.returncode,z.stdout,z.stderr,want)
assert h==digest()
if n==3:
 leaf=ds[-1];elsewhere=tmp/'away'/leaf.name;leaf.rename(elsewhere);z=run(provider);assert z.returncode==127 and not z.stdout and not z.stderr;elsewhere.rename(leaf)
print('paired startup depth',n,'owners and order' if n<=8 else 'reference accepted, owned profile correctly refused')
PY
done
echo 'PASS native startup chain: 2/3/8 owned $ORIGIN objects, exact indirect provider inodes, ancestor values and constructor/finalizer order; bound and missing-leaf refusal'
