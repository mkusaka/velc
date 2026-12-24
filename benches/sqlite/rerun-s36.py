import argparse,csv,hashlib,json,os,random,resource,statistics,subprocess,tempfile,time
from pathlib import Path
p=argparse.ArgumentParser()
for a in ('core','candidate','musl','sqlite'):p.add_argument('--'+a,type=lambda s:Path(s).resolve(),required=True)
p.add_argument('--rounds',type=int,default=15)
p.add_argument('--cpu',type=int,default=7)
p.add_argument('--old-sha',required=True)
p.add_argument('--candidate-sha',required=True)
a=p.parse_args();assert a.rounds>=15
assert a.cpu in os.sched_getaffinity(0)
def sha(f):
 with open(f,'rb') as s:return hashlib.file_digest(s,'sha256').hexdigest()
src=a.sqlite; app=Path(__file__).with_name('bench.c')
pins={'sqlite3.c':'e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8','sqlite3.h':'abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea'}
assert all(sha(src/k)==v for k,v in pins.items())
env={'PATH':os.environ['PATH'],'LC_ALL':'C','TZ':'UTC0'}
def run(args,cwd):return subprocess.check_output(list(map(str,args)),cwd=cwd,env=env,timeout=120,text=True)
def emit(**o):print(json.dumps(o,sort_keys=True),flush=True)
cpu=a.cpu;rng=random.Random(314721)
assert sha(a.core/'libvelc.a')==a.old_sha
assert sha(a.candidate/'libvelc.a')==a.candidate_sha
with tempfile.TemporaryDirectory(prefix="velc-sqlite-s36-") as d:
 d=Path(d);m=a.musl/'bin/musl-gcc'
 for compiler,tag in ((m,'common'),('cc','glibc')):
  for f,name in ((src/'sqlite3.c','sqlite'),(app,'bench')):
   run([compiler,'-std=c11','-D_GNU_SOURCE','-O2','-g0','-DSQLITE_TEMP_STORE=3','-I',src,'-c',f,'-o',d/(tag+'-'+name+'.o')],d)
 shared=['common-sqlite.o','common-bench.o']
 velc=['ld','-static','-z','noexecstack',a.core/'crt1.o',*shared,a.core/'libvelc.a']
 run([*velc,'-o','velc-a'],d);run([*velc,'-o','velc-b'],d)
 new_archive=sha(a.candidate/'libvelc.a')
 assert a.candidate_sha==new_archive
 run(['ld','-static','-z','noexecstack',a.candidate/'crt1.o',*shared,a.candidate/'libvelc.a','-o','velc-new'],d)
 assert sha(a.candidate/'libvelc.a')==new_archive
 run([m,'-static','-no-pie',*shared,'-lm','-o','musl'],d)
 run(['cc','-static','-no-pie','glibc-sqlite.o','glibc-bench.o','-lm','-o','glibc'],d)
 names=['velc-a','velc-b','velc-new','musl','glibc'];assert sha(d/'velc-a')==sha(d/'velc-b')
 for n in names:assert 'INTERP' not in run(['readelf','-lW',d/n],d)
 assert sha(d/'common-bench.o')=="d3d77dbc86d38daefeec1c978fc52aea7210c295ea7ef6be6739755763615737"
 assert sha(d/'common-sqlite.o')=="3ec77bdb6683bece6ca650c469ea05e80610d1ee52414edbad24b5e9489eabc4"
 emit(cpu=cpu,rounds=a.rounds,seed=314721,load_initial=os.getloadavg(),upstream=pins,fixture=sha(app),objects={f.name:sha(f) for f in d.glob('*.o')},
  elf={n:sha(d/n) for n in names},archives={'velc_old':sha(a.core/'libvelc.a'),'velc_new':new_archive,'musl':sha(a.musl/'lib/libc.a'),
  'glibc':sha(run(['cc','-print-file-name=libc.a'],d).strip())},glibc=run(['getconf','GNU_LIBC_VERSION'],d).strip(),kernel=os.uname().release,
  compiler=run(['cc','-dumpfullversion'],d).strip(),glibc_objects='same source and options, own glibc C11 headers')
 digest="f572b9d5fb1764a1"
 if True:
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
  # Reap exactly one child in a fresh single-purpose supervisor per measurement.
  # A process that previously reaped any benchmark cannot report per-child high water.
  rss_src=Path(__file__).with_name("rss-child.c")
  run(["cc","-static","-O2","-std=c11","-Wall","-Wextra","-Werror",rss_src,"-o","rss-child"],d)
  emit(diagnostic="separate_child_peak_rss_identity",source=sha(rss_src),elf=sha(d/"rss-child"))
  for r in range(3):
   order=names[:];rng.shuffle(order)
   for n in order:
    observed,maxrss=run(['taskset','-c',cpu,d/'rss-child',d/n],d).split()
    assert observed==digest
    emit(diagnostic='separate_child_peak_rss',round=r,provider=n,digest=observed,maxrss_kib=int(maxrss))
 emit(load_final=os.getloadavg())
