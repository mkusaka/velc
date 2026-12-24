from pathlib import Path
import os,random,subprocess,time,json,statistics,sys
from resource import getrusage,RUSAGE_CHILDREN
import argparse
ap=argparse.ArgumentParser()
for a in ('musl','glibc','before','candidate','output'):ap.add_argument('--'+a,required=True,type=Path)
ap.add_argument('--cpu',type=int,default=min(os.sched_getaffinity(0)))
args=ap.parse_args()
b=Path(__file__).resolve().parent;cpu=args.cpu;os.sched_setaffinity(0,{cpu});rng=random.Random(1941)
def micros():
 z=getrusage(RUSAGE_CHILDREN);return (z.ru_utime+z.ru_stime)*1e6
exe={'musl':args.musl.resolve(),'glibc':args.glibc.resolve(),'velc':args.before.resolve(),'tier':args.candidate.resolve(),'tier-A':args.candidate.resolve()};rows=[]
for k in ('arith','gc','strings'):
 expected=None
 for run in range(10):
  seq=list(exe);rng.shuffle(seq)
  for arm in seq:
   before=micros();start=time.monotonic_ns()
   res=subprocess.run([str(exe[arm]),str(b/(k+'.lua'))],env={'LC_ALL':'C','TZ':'UTC0','LUA_PATH':'','LUA_CPATH':''},capture_output=True,check=True,timeout=20)
   wall=(time.monotonic_ns()-start)/1e3;cpuus=micros()-before
   if expected is None:expected=res.stdout
   assert res.stdout==expected and not res.stderr
   if run:rows.append({'case':k,'arm':arm,'trial':run,'wall_us':round(wall,3),'cpu_us':round(cpuus,3)})
 print(k,{a:round(statistics.median(z['cpu_us'] for z in rows if z['case']==k and z['arm']==a)/1000,3) for a in exe},flush=True)
args.output.write_text(json.dumps({'timing':'local child user+system and wall, includes ELF startup, nine interleaved trials after warmup; separate native glibc SDK build; no universal claim','cpu':cpu,'rows':rows},indent=1)+'\n')
