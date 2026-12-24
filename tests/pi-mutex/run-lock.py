#!/usr/bin/env python3
import argparse, hashlib, json, os, pathlib, random, statistics, subprocess, tempfile
p=argparse.ArgumentParser()
for n in ['old','new','musl']:p.add_argument('--'+n,type=lambda s:pathlib.Path(s).resolve(),required=True)
p.add_argument('--rounds',type=int,default=15)
a=p.parse_args();assert a.rounds>=11
def call(args,cwd):return subprocess.check_output(list(map(str,args)),cwd=cwd,text=True,timeout=30,env={'PATH':os.environ['PATH'],'LC_ALL':'C'})
def sha(x):return hashlib.file_digest(open(x,'rb'),'sha256').hexdigest()
cpu=min(os.sched_getaffinity(0));rng=random.Random(489374)
src=pathlib.Path(__file__).with_name('lock-bench.c')
with tempfile.TemporaryDirectory() as d:
 d=pathlib.Path(d);obj=d/'bench.o'
 call([a.musl/'bin/musl-gcc','-std=c11','-O3','-fno-builtin','-c',src,'-o',obj],d)
 arms={'old-a':a.old,'old-b':a.old,'new':a.new}
 for name,lib in arms.items():call(['ld','-static','-z','noexecstack',lib/'crt1.o',obj,lib/'libvelc.a','-o',name],d)
 call([a.musl/'bin/musl-gcc','-static','-no-pie',obj,'-o','musl'],d)
 call(['cc','-static','-no-pie',obj,'-o','glibc'],d)
 names=[*arms,'musl','glibc']; rows=[]
 paths={'old':a.old/'libvelc.a','new':a.new/'libvelc.a','musl':a.musl/'lib/libc.a',
        'glibc':pathlib.Path(call(['cc','-print-file-name=libc.a'],d).strip()).resolve()}
 print(json.dumps(dict(cpu=cpu,object_sha=sha(obj),elffiles={n:sha(d/n) for n in names},archives={k:[str(v),sha(v)] for k,v in paths.items()},glibc=call(['getconf','GNU_LIBC_VERSION'],d).strip(),host=os.uname().release)),flush=True)
 assert sha(d/'old-a')==sha(d/'old-b')
 digests={}
 for r in range(a.rounds):
  batch=[(n,s) for n in names for s in list(range(6))];rng.shuffle(batch)
  for n,s in batch:
   mode,digest,value=map(int,call(['taskset','-c',cpu,d/n,s],d).split())
   assert mode==s and digest==(200000*199999//2)%(2**32);digests[s]=digest;moved=0
   rows.append(dict(r=r,provider=n,mutex_mode=s,ns=value,moves=moved,digest=digest));print(json.dumps(rows[-1]),flush=True)
 for s in digests:
  for n in names:
   v=[x['ns'] for x in rows if x['mutex_mode']==s and x['provider']==n]
   m=statistics.median(v);q=statistics.quantiles(v,n=4)
   print(json.dumps(dict(provider=n,mutex_mode=s,median_ns=m,mad_ns=statistics.median(abs(y-m) for y in v),q1_ns=q[0],q3_ns=q[2],min_ns=min(v),max_ns=max(v))))
