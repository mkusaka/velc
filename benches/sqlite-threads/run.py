#!/usr/bin/env python3
import argparse,hashlib,json,os,random,resource,statistics,subprocess,sys,tempfile,time
from pathlib import Path
sys.dont_write_bytecode=True
from oracle import digest,N,Q
def sha(f):
    with open(f,'rb') as s:return hashlib.file_digest(s,'sha256').hexdigest()
p=argparse.ArgumentParser()
for a in ('core','musl','sqlite'):
    p.add_argument('--'+a,type=lambda s:Path(s).resolve(),required=True)
p.add_argument('--cpus',default='5,6,7,8')
p.add_argument('--rounds',type=int,default=11)
p.add_argument('--sqlite-object',type=lambda s:Path(s).resolve())
a=p.parse_args()
cpus=[int(x) for x in a.cpus.split(',')]
assert len(cpus)==len(set(cpus))==4 and 0 not in cpus and set(cpus)<=os.sched_getaffinity(0)
assert a.rounds>=11
cwd=Path(__file__).resolve().parent
pins={'sqlite3.c':'e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8','sqlite3.h':'abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea'}
assert all(sha(a.sqlite/k)==v for k,v in pins.items())
env={'PATH':os.environ['PATH'],'LC_ALL':'C','TZ':'UTC0'}
expect=digest()
rng=random.Random(492930)
def run(argv,*,timeout=120):
    return subprocess.check_output([str(x) for x in argv],cwd=d,env=env,timeout=timeout,text=True)
def emit(**r): print(json.dumps(r,sort_keys=True),flush=True)
def check_resources():
    disk=os.statvfs(cwd)
    if disk.f_bavail*disk.f_frsize<1_300_000_000:raise SystemExit('less than requested workspace free space; not running')
check_resources()
with tempfile.TemporaryDirectory(prefix='velc-sqlite-pthreads-') as tmp:
    d=Path(tmp)
    m=a.musl/'bin/musl-gcc'
    fixed='3ec77bdb6683bece6ca650c469ea05e80610d1ee52414edbad24b5e9489eabc4'
    for compiler,tag in ((m,'common'),('cc','glibc')):
        for f,name in ((a.sqlite/'sqlite3.c','sqlite'),(cwd/'bench.c','bench')):
            target=d/(tag+'-'+name+'.o')
            if tag=='common' and name=='sqlite' and a.sqlite_object:
                assert sha(a.sqlite_object)==fixed
                target.write_bytes(a.sqlite_object.read_bytes())
            else:
                run([compiler,'-std=c11','-D_GNU_SOURCE','-O2','-g0','-DSQLITE_TEMP_STORE=3','-I',a.sqlite,'-c',f,'-o',target])
    assert sha(d/'common-sqlite.o')==fixed
    shared=['common-sqlite.o','common-bench.o']
    v=['ld','-static','-z','noexecstack',a.core/'crt1.o',*shared,a.core/'libvelc.a']
    names=['velc-a','velc-b','musl','glibc']
    for nm in names[:2]:run([*v,'-o',nm])
    run([m,'-static','-no-pie',*shared,'-lm','-pthread','-o','musl'])
    run(['cc','-static','-no-pie','glibc-sqlite.o','glibc-bench.o','-lm','-pthread','-o','glibc'])
    run(['cc','-static','-Wall','-Wextra','-Werror','-O2',cwd/'rss-child.c','-o','rss-child'])
    assert sha(d/'velc-a')==sha(d/'velc-b')
    for nm in names:
        assert 'INTERP' not in run(['readelf','-lW',nm]) and not run(['nm','-u',nm])
    emit(upstream=pins,fixture=sha(cwd/'bench.c'),oracle=sha(cwd/'oracle.py'),expected=expect,rows_per_worker=N,
         indexed_queries_per_worker=Q,rounds=a.rounds,seed=492930,cpus=cpus,glibc=run(['getconf','GNU_LIBC_VERSION']).strip(),
         compiler=run(['cc','-dumpfullversion']).strip(),kernel=os.uname().release,
         archives={'velc':sha(a.core/'libvelc.a'),'musl':sha(a.musl/'lib/libc.a'),
                   'glibc':sha(run(['cc','-print-file-name=libc.a']).strip())},
         objects={f.name:sha(f) for f in d.glob('*.o')},elf={n:sha(d/n) for n in names},
         glibc_objects='separate glibc headers; identical source and options')
    cases=[(n,w) for n in names for w in (1,4)]
    sample={(n,w):[] for n,w in cases}
    def pin(w):return ','.join(map(str,cpus[:w]))
    for r in range(a.rounds):
        order=cases[:];rng.shuffle(order)
        for n,w in order:
            before=resource.getrusage(resource.RUSAGE_CHILDREN);t=time.monotonic_ns()
            observed=run(['taskset','-c',pin(w),d/n,w],timeout=12).splitlines()
            wall=time.monotonic_ns()-t;after=resource.getrusage(resource.RUSAGE_CHILDREN)
            cpu=round(((after.ru_utime+after.ru_stime)-(before.ru_utime+before.ru_stime))*1e9)
            assert observed==[expect]*w,(n,w,observed)
            sample[n,w].append((wall,cpu))
            emit(round=r,provider=n,workers=w,wall_ns=wall,cpu_ns=cpu,insert_rows_per_s=N*w*1e9/wall,digests=observed)
    for n,w in cases:
        for i,k in enumerate(('wall_ns','cpu_ns')):
            v=[x[i] for x in sample[n,w]]
            med=statistics.median(v);q=statistics.quantiles(v,n=4)
            emit(provider=n,workers=w,metric=k,median=med,mad=statistics.median(abs(x-med) for x in v),q1=q[0],q3=q[2])
    emit(diagnostic='rss_identity',source=sha(cwd/'rss-child.c'),elf=sha(d/'rss-child'))
    for r in range(3):
        order=cases[:];rng.shuffle(order)
        for n,w in order:
            *s,rss=run(['taskset','-c',pin(w),d/'rss-child',d/n,w],timeout=12).splitlines()
            assert s==[expect]*w and 0<int(rss)<96*1024
            emit(diagnostic='separate_wait4_peak_rss',provider=n,workers=w,round=r,maxrss_kib=int(rss),digests=s)
