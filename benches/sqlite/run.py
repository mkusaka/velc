import argparse,hashlib,json,os,random,resource,statistics,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser()
for a in ('core','musl','sqlite'):p.add_argument('--'+a,type=lambda s:Path(s).resolve(),required=True)
p.add_argument('--rounds',type=int,default=15);a=p.parse_args();assert a.rounds>=13
def sha(f):
 with open(f,'rb') as s:return hashlib.file_digest(s,'sha256').hexdigest()
src=a.sqlite; app=Path(__file__).with_name('bench.c')
pins={'sqlite3.c':'e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8','sqlite3.h':'abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea'}
assert all(sha(src/k)==v for k,v in pins.items())
env={'PATH':os.environ['PATH'],'LC_ALL':'C','TZ':'UTC0'}
def run(args,cwd):return subprocess.check_output(list(map(str,args)),cwd=cwd,env=env,timeout=120,text=True)
def emit(**o):print(json.dumps(o,sort_keys=True),flush=True)
cpu=min(os.sched_getaffinity(0));rng=random.Random(314721)
with tempfile.TemporaryDirectory() as d:
 d=Path(d);m=a.musl/'bin/musl-gcc'
 for compiler,tag in ((m,'common'),('cc','glibc')):
  for f,name in ((src/'sqlite3.c','sqlite'),(app,'bench')):
   run([compiler,'-std=c11','-D_GNU_SOURCE','-O2','-g0','-DSQLITE_TEMP_STORE=3','-I',src,'-c',f,'-o',d/(tag+'-'+name+'.o')],d)
 shared=['common-sqlite.o','common-bench.o']
 velc=['ld','-static','-z','noexecstack',a.core/'crt1.o',*shared,a.core/'libvelc.a']
 run([*velc,'-o','velc-a'],d);run([*velc,'-o','velc-b'],d)
 run([m,'-static','-no-pie',*shared,'-lm','-o','musl'],d)
 run(['cc','-static','-no-pie','glibc-sqlite.o','glibc-bench.o','-lm','-o','glibc'],d)
 names=['velc-a','velc-b','musl','glibc'];assert sha(d/'velc-a')==sha(d/'velc-b')
 for n in names:assert 'INTERP' not in run(['readelf','-lW',d/n],d)
 emit(cpu=cpu,upstream=pins,fixture=sha(app),objects={f.name:sha(f) for f in d.glob('*.o')},
  elf={n:sha(d/n) for n in names},archives={'velc':sha(a.core/'libvelc.a'),'musl':sha(a.musl/'lib/libc.a'),
  'glibc':sha(run(['cc','-print-file-name=libc.a'],d).strip())},glibc=run(['getconf','GNU_LIBC_VERSION'],d).strip(),kernel=os.uname().release,
  compiler=run(['cc','-dumpfullversion'],d).strip(),glibc_objects='same source and options, own glibc C11 headers')
 sample={n:[] for n in names}; digest=None
 for r in range(a.rounds):
  order=names[:];rng.shuffle(order)
  for n in order:
   c=resource.getrusage(resource.RUSAGE_CHILDREN);t=time.monotonic_ns()
   observed=run(['taskset','-c',cpu,d/n],d).strip()
   wall=time.monotonic_ns()-t;b=resource.getrusage(resource.RUSAGE_CHILDREN)
   cpu_ns=round(((b.ru_utime+b.ru_stime)-(c.ru_utime+c.ru_stime))*1e9)
   if digest is None:digest=observed
   assert observed==digest=="f572b9d5fb1764a1"
   sample[n].append((wall,cpu_ns));emit(round=r,provider=n,digest=observed,wall_ns=wall,cpu_ns=cpu_ns)
 for n in names:
  for i,k in enumerate(('wall_ns','cpu_ns')):
   v=[x[i] for x in sample[n]];med=statistics.median(v);q=statistics.quantiles(v,n=4)
   emit(provider=n,metric=k,median=med,mad=statistics.median(abs(x-med) for x in v),q1=q[0],q3=q[2])
