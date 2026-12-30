set -euo pipefail
d=$(mktemp -d); root=$PWD; export d
lscpu
base=c995eb59632f4f316ce0bccf864ff788b89bc07179f1a0324025d54014dce43b
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$base" "$survey"
git archive "$survey" tests/slice-survey | tar -x -C "$d" --strip-components=2
git diff "$base" HEAD --stat
git restore --source="$base" crates/velc-mem/src/{fill,transfer,raw_aarch64}.rs
if [[ $(uname -m) == aarch64 ]]; then
 cp -r "$SDK/lib" "$d/new"; cp "$WORK/run/objs/core.o" "$d/new.o"
 python3 tools/aarch64/build.py --out "$WORK/run/objs" --verus "$VERUS" core
 cp "$WORK/run/objs/core.o" "$d/old.o"
 python3 tools/aarch64/sdk.py --objects "$WORK/run/objs" --prefix "$d/before"
 mv "$d/before/lib" "$d/old"
else
 cp -r "$SDK" "$d/new"; cp "$SDK/velc.o" "$d/new.o"
 bash tools/quick-build.sh default
 cp -r "$SDK" "$d/old"; cp "$SDK/velc.o" "$d/old.o"
fi
for v in old new; do
 size "$d/$v.o"; nm -S "$d/$v.o" | grep -E ' (memcpy|memmove|memset)$'
 python3 tests/archive/size.py "$MUSL" "$d/$v"
done
cd "$d"
sha256sum old.o new.o
for v in old new; do
 for sec in .text.memset .text.memmove .text.velc.memcpy; do
  objcopy --dump-section "$sec=$v$sec" "$v.o" "$v.tmp.o"
  test -s "$v$sec"; sha256sum "$v$sec"
 done
done
head -n 17 "bench.c" >"probe.c"
cat >>"probe.c" <<'C'
static unsigned char slice_dest[8192] __attribute__((aligned(4096)));
int main(int argc, char **argv) {
 int all=argc>1;
 for(int n=0;n<=259;n++) for(int j=0;j<64;j++) {
  if(!all && j!=0 && j!=31 && j!=((16-n)&15))continue;
  int len=n<=256?n:n==257?512:n==258?1024:4096;
  unsigned char *x=slice_dest+64+j;
  int k=all?4096:8192;
  for(int i=-1;i<=len;i++) x[i]=13;
  void *p=memset(x,97,len); assert(p==x);
  assert(x[-1]==13 && x[len]==13);
  for(int i=0;i<len;i++) assert(x[i]==97);
  uint64_t start=now();
  for(int i=0;i<k;i++){asm volatile("" ::: "memory"); memset(x,97,len);}
  uint64_t stop=now();
  printf("%d %d %lu\n",n,j,(unsigned long)(stop-start));
 }
}
C
cat >"fixed.ld" <<'LD'
SECTIONS {
 .caller 0x600000 : { main.o(.text .text.*) }
 .fill 0x610000 : { *(.text.memset) *memset.lo(.text) }
 .buffers 0x640000 (NOLOAD) : { main.o(.bss .bss.*) }
} INSERT BEFORE .text;
LD
python3 -u - <<'PY'
import sys,os,subprocess,statistics,hashlib,itertools
from pathlib import Path
exec(Path('run.py').read_text().split('with tempfile.TemporaryDirectory')[0].replace("'-Wl,--build-id=none'", "'-Wl,--build-id=none','-Wl,-T,fixed.ld'"))
os.rename('new','newlib');os.rename('old','oldlib')
libs=[Path('newlib'),musl/'lib']; link('probe.c');os.rename('v','new');os.rename('m','musl')
libs=[Path('oldlib')];link('probe.c');os.rename('v','old')
for v,expected in [('old','85426a72a5733a589519e42720f8786753cc95ca07de43e2f292aafd6de648bd'),('new','06674392717e47a317de7aecd058ad035c50c649e7ea68d7351d30c04b1ab2b1')]:
 assert hashlib.sha256(Path(v+'.text.memset').read_bytes()).hexdigest()==expected
for sec in ['.text.memmove','.text.velc.memcpy']:
 assert Path('old'+sec).read_bytes()==Path('new'+sec).read_bytes()
lib=Path('oldlib');archive=lib/'libc.a';med=statistics.median
cases=['old','new','musl']
for v in ['old','new']:
 name=v+'iso'
 run('objcopy','--only-section=.text.memset',v+'.o','fill.o')
 run('gcc','-static','-no-pie','-nostdlib','-Wl,--build-id=none','-Wl,-T,fixed.ld','-o',name,lib/'crt1.o','main.o','fill.o','-Wl,--start-group',archive,'-lgcc','-lgcc_eh','-Wl,--end-group')
 cases.append(name);print('checking',v,name)
 for f in (v,name):
  run('objcopy','--dump-section','.fill='+f+'.code',f,'tmp.o')
  assert Path(f+'.code').read_bytes()==Path(v+'.text.memset').read_bytes()
for e in cases:
 loc={r.split()[-1]:int(r.split()[0],16) for r in run('nm',e).splitlines() if r.split()[-1] in ['main','slice_dest','memset']}
 assert loc=={'main':0x600000,'slice_dest':0x640000,'memset':0x610000},loc
os.sched_setaffinity(0,{max(os.sched_getaffinity(0))})
def sample(e,all):
 return {(int(n),int(j)):int(t)/(4096 if all else 8192) for n,j,t in (row.split() for row in run('./'+('old' if e=='control' else e),*(['all'] if all else [])).splitlines())}
def assess(order,rounds,all):
 s={e:[] for e in order}
 for i in range(rounds):
  for e in order:s[e].append(sample(e,all))
  order=order[1:]+order[:1]
 result=[]
 for e in s:
  bad=[];maxima=[];cost=[]
  for n,j in s[e][0]:
   a,b,c=([r[n,j] for r in s[k]] for k in ['old',e,'control']);ratio=med(b)/med(a+c)
   if n in (0,1,2,4,8,16,32,48,64,96,128,144) and j==0:cost.append(round(med(b),3))
   if sorted(b)[1]>sorted(a+c)[-3]:bad.append((round(ratio,3),n,j))
   if ratio>1.02:maxima.append((round(ratio,3),n,j))
  if e in ('oldiso','newiso','new','control'):
   apart=[];full=[]
   for n,j in s[e][0]:
    a,b,c=([r[n,j] for r in s[k]] for k in ['old',e,'control'])
    if min(b)>max(a if e=='control' else a+c):full.append((n,j))
    if sorted(b[:9])[1]>sorted(a[:9])[-2] and sorted(b[9:])[1]>sorted(a[9:])[-2]:apart.append((n,j))
   print('SPREAD',e,len(full),full[:12],'halves',len(apart),apart[:12])
  print('ALL'  if all else 'SCREEN',e,cost,len(bad),sorted(bad,reverse=True)[:4],len(maxima),sorted(maxima,reverse=True)[:3])
  if e not in ('old','musl','control'):result.append((len(bad)+len(maxima),cost[4],e))
 return [e for _,_,e in sorted(result)[:4]]
assess(cases+['control'],18,True)
PY
