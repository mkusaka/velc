"""Paired single-core C-object timing. A/A controls expose noisy workloads, not speed claims."""
import argparse,csv,hashlib,json,os,statistics,subprocess
from pathlib import Path
def call(cmd):return subprocess.check_output(list(map(str,cmd)),text=True).strip()
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def main():
 p=argparse.ArgumentParser()
 for k in ('core','musl','out'):p.add_argument('--'+k,type=Path,required=True)
 p.add_argument('--cpu',type=int,required=True);p.add_argument('--samples',type=int,default=9)
 a=p.parse_args();d=a.out.resolve();m=a.musl.resolve();c=a.core.resolve();d.mkdir(parents=True,exist_ok=False)
 assert a.cpu in os.sched_getaffinity(0) and 5<=a.samples<=31
 obj=d/'harness.o';mc=m/'bin/musl-gcc';gc=Path(call(['cc','-print-file-name=libm.so.6'])).resolve();ms=m/'lib/libc.so';g=d/'glibc-host';t=d/'musl-host'
 call([mc,'-std=c11','-O3','-Wall','-Wextra','-Werror','-fno-builtin','-fno-lto','-fPIC','-c',Path(__file__).with_name('numeric_bench.c'),'-o',obj]);call(['cc',obj,'-ldl','-o',g]);call([mc,obj,'-ldl','-o',t])
 objs=[c/'libvelc.a'];leaf=d/'native.so';copy=d/'native-aa.so';call(['ld','-shared','-Bsymbolic-functions','-z','defs','-z','noexecstack','-o',leaf,*['-u'+n for n in ('atan2','cos','exp','log','pow','sin')],*objs]);assert '(NEEDED)' not in call(['readelf','-dW',leaf]);copy.write_bytes(leaf.read_bytes());assert sha(copy)==sha(leaf)
 affinity=['taskset','-c',str(a.cpu)];backends={'velc':[ms,t,leaf,leaf],'musl':[ms,t,ms,ms],'velc_aa':[ms,t,copy,copy],'glibc':[g,gc,gc]}
 wrong=subprocess.run(list(map(str,affinity+[ms,t,leaf,ms])),capture_output=True);assert wrong.returncode==66
 rows=[];hashes={}
 for rep in range(-1,a.samples):
  keys=list(backends);rotation=rep%4;keys=keys[rotation:]+keys[:rotation]
  if rep&1:keys=keys[::-1]
  for name in keys:
   seen=set()
   for line in call(affinity+backends[name]).splitlines():
    op,w,n,dt,h=line.split(',');key=(name,op,w);assert (op,w) not in seen and int(n)==262144 and int(dt)>0;seen.add((op,w));assert hashes.setdefault(key,h)==h
    if rep>=0:rows.append(dict(backend=name,workload=w,op=op,round=rep,ns=int(dt),calls=int(n),digest=h))
   assert len(seen)==12
 keys=sorted({(r['op'],r['workload']) for r in rows});summary={}
 for op,w in keys:
  assert hashes['velc',op,w]==hashes['musl',op,w]==hashes['velc_aa',op,w],(op,w)
  vals={n:[r['ns']/r['calls'] for r in rows if (r['backend'],r['op'],r['workload'])==(n,op,w)] for n in backends}
  med={n:round(statistics.median(v),3) for n,v in vals.items()};summary[f'{op}/{w}']={'ns_per_call_median':med,'aa_relative':round(med['velc_aa']/med['velc']-1,4),'glibc_same_output_digest':hashes['velc',op,w]==hashes['glibc',op,w]}
 with (d/'samples.csv').open('w') as f:
  writer=csv.DictWriter(f,fieldnames=list(rows[0]),lineterminator='\n');writer.writeheader();writer.writerows(rows)
 report=dict(schema=1,samples=a.samples,cpu=a.cpu,cpu_model=next(l.split(':',1)[1].strip() for l in Path('/proc/cpuinfo').read_text().splitlines() if l.startswith('model name')),glibc=call(['getconf','GNU_LIBC_VERSION']),candidate_objects={p.name:sha(p) for p in objs},harness=sha(obj),candidate_leaf=sha(leaf),musl=sha(ms),glibc_libm=sha(gc),wrong_owner_rejected=True,candidate_and_musl_value_digests_match=True,summary=summary,note='Outside library execution time, sample medians not universal speed claims; large trig inputs deliberately use actual range reduction; glibc bits can differ legitimately. A/A separate paths use identical candidate bytes.')
 (d/'report.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(summary))
if __name__=='__main__':main()
