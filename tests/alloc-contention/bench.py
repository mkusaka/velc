import subprocess,sys,random,statistics,collections,os,time,json
from pathlib import Path as P
t=P(sys.argv[1]);reps=int(sys.argv[2]);tag='run';rng=random.Random(27420);names=['before','same','after','musl','glibc'];cases=[(1,1,0,150000),(1,16,2,12000),(2,16,0,6500),(4,16,0,3200),(4,16,1,3200),(4,16,2,3200),(4,64,2,800)];stats=collections.defaultdict(lambda:collections.defaultdict(list));dg={};available=sorted(os.sched_getaffinity(0)); assert len(available)>=4; cores=available[:4]; path=t/('timing-'+tag+'.tsv')
with path.open('w',buffering=1) as out:
 for rep in range(reps):
  rng.shuffle(cases)
  for key in cases:
   rng.shuffle(names)
   for name in names:
    ns,sm=map(int,subprocess.check_output(['taskset','-c',(str(cores[0]) if key[0]==1 else ','.join(map(str,cores))),str(t/name),*map(str,key)],timeout=30).split());dg.setdefault(key,sm);assert dg[key]==sm;v=ns/(key[0]*key[1]*key[3]);stats[key][name].append(v);print(rep,*key,name,ns,sm,sep='\t',file=out)
if os.environ.get('VELC_BENCH_TSV'):
 import shutil;shutil.copyfile(path,os.environ['VELC_BENCH_TSV'])
for k in sorted(stats):
 print(k, ' '.join('%s:%.2f'%(n,statistics.median(stats[k][n])) for n in ['before','same','after','musl','glibc']),flush=True)
