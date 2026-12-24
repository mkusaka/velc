#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
p=$(realpath "${1:-target/velc}");d="$ROOT/target/tests/cxx-bounded";mkdir -p "$d"
ref=$MUSL_PREFIX/lib
src="$ROOT/tests/apps/cxx-bounded.cc"
cxx=${CXX:-c++};cc="$MUSL_PREFIX/bin/musl-gcc"
flags=(-std=c++20 -O2 -fno-exceptions -fno-rtti -fno-builtin -fno-asynchronous-unwind-tables -fstack-protector-all -Wall -Wextra -Werror)
cd "$d"
"$cxx" "${flags[@]}" -fno-pie -c "$src" -o app.o
"$cxx" "${flags[@]}" -fPIC -c "$src" -o pic.o
cb=$("$cxx" -print-file-name=crtbeginT.o);ce=$("$cxx" -print-file-name=crtend.o)
cbs=$("$cxx" -print-file-name=crtbeginS.o);ces=$("$cxx" -print-file-name=crtendS.o)
for nm in app.o pic.o;do
  for sym in __cxa_atexit __dso_handle malloc free write;do nm -u "$nm" |grep -wq "$sym";done
done
for side in musl velc;do
  obj=$ref;arc=$obj/libc.a
  if [[ $side == velc ]];then obj=$p;arc="$obj/libvelc.a";fi
  ld -static -z noexecstack -Map="$side-exec.map" -o "$side-exec" "$obj/crt1.o" "$cb" app.o "$arc" "$ce"
  ld -static -pie --no-dynamic-linker -z now -z relro -z noexecstack -z text -Map="$side-spie.map" -o "$side-spie" "$obj/rcrt1.o" "$cbs" pic.o "$arc" "$ces"
  for n in exec spie;do test -z "$(nm -u "$side-$n")"; if readelf -lWd "$side-$n"|grep -Eq 'INTERP|NEEDED';then exit 1;fi;done
done
grep -Fq 'libvelc.a(allocator.o)' velc-exec.map
grep -Fq 'libvelc.a(runtime.o)' velc-spie.map
if grep -E '/libc\.a\(|libstdc\+\+|libgcc\.a' velc-exec.map velc-spie.map;then exit 1;fi
if ld -static -o missing "$p/crt1.o" "$cb" app.o "$ce" 2>missing.log;then exit 1;fi
test ! -f missing; grep -q 'undefined reference' missing.log
"$cc" -pie "-Wl,-z,now,--dynamic-linker,$d/chosen" pic.o -o dyn
test "$(readelf -dW dyn |sed -n 's/.*(NEEDED).*\[\([^]]*\)\].*/\1/p')" = libc.so
readelf -lW dyn|grep -Fq "Requesting program interpreter: $d/chosen"
python3 - "$p" "$ref" "$cb" "$ce" "$cbs" "$ces" <<'PY'
import hashlib,json,os,subprocess,sys
from pathlib import Path
core,ref,*crt=map(Path,sys.argv[1:])
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def case(args):
 if len(args)!=2:return (20,b'construct\ndestroy\n')
 if any(not q.isascii() or not q.isdigit() or int(q)>0xffffffff for q in args):return (21 if not args[0].isdigit() or int(args[0])>0xffffffff else 22,b'construct\ndestroy\n')
 seed,key=map(int,args);vals=[]
 for _ in range(257):seed=(1664525*seed+1013904223)&0xffffffff;vals.append(seed%251)
 checksum=7
 for x in sorted(vals): checksum=(checksum*127+x)&0xffffffffffffffff
 return 0,f"construct\n257\n{sum(x<key for x in vals)}\n{vals.count(key)}\n{checksum}\ndestroy\n".encode()
allargs=[[],['1'],['default','2'],['0','-1'],['4294967296','5']]+[[str(a),str(b)] for a in [0,1,42,123456789,4294967295] for b in [0,17,250,251,4294967295]]
rows=[]
for side,provider in [('musl',ref/'libc.so'),('velc',core/'libc.so')]:
 link=Path('chosen');link.unlink(missing_ok=True);link.symlink_to(provider)
 assert os.stat(link).st_ino==os.stat(provider).st_ino and os.stat(link).st_dev==os.stat(provider).st_dev
 for mode,elf in [('exec',side+'-exec'),('static-pie',side+'-spie'),('native-dynamic','dyn')]:
  for argv in allargs:
   r=subprocess.run(['./'+elf,*argv],env={'LC_ALL':'C'},capture_output=True,timeout=5);rc,want=case(argv)
   assert (r.returncode,r.stdout,r.stderr)==(rc,want,b''),(side,mode,argv,r.returncode,r.stdout,r.stderr)
   rows.append({'runtime':side,'linkage':mode,'argv':argv,'status':rc,'output_sha256':hashlib.sha256(want).hexdigest()})
report={'scope':'C++20 bounded standard algorithms, charconv and RAII C allocation, real GCC constructor/finalizer objects; no general vector/exception/RTTI runtime claim','compiler':subprocess.check_output([os.environ.get('CXX','c++'),'--version'],text=True).splitlines()[0], 'app_etexec':sha('app.o'),'app_pic':sha('pic.o'),'compiler_crt':{p.name:sha(p) for p in crt},'candidate_archive_sha256':sha(core/'libvelc.a'),'candidate_interpreter_sha256':sha(core/'libc.so'),'same_dynamic_elf_sha256':sha('dyn'),'no_runtime_not_linkable':True,'cases':rows}
Path('report.json').write_text(json.dumps(report,indent=2)+'\n');print(f'PASS C++20 bounded ABI: {len(rows)} native fixture rows, three linkages, constructor and destructor verified')
PY
