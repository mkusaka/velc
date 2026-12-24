"""Audit pinned math driver behavior independently of musl-vs-candidate differential comparisons."""
import argparse,concurrent.futures,hashlib,json,os,re,subprocess,sys
from pathlib import Path
PIN="18e28496adee3d84fefdda6efcb9c5b8996a2398"
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def run(cmd,cwd=None):
 try:
  x=subprocess.run(list(map(str,cmd)),cwd=cwd,env={'LC_ALL':'C','PATH':'/usr/bin:/bin'},text=True,capture_output=True,timeout=25)
  return x.returncode,x.stdout,x.stderr
 except subprocess.TimeoutExpired:return 124,'','test timeout'
def main():
 p=argparse.ArgumentParser()
 for s in ['source','core','musl','abi','out']:p.add_argument('--'+s,required=True,type=Path)
 arg=p.parse_args();source,core,musl,abi,out=[getattr(arg,s).resolve() for s in ['source','core','musl','abi','out']];out.mkdir(parents=True,exist_ok=False)
 assert run(['git','-C',source,'rev-parse','HEAD'])[:2]==(0,PIN+'\n');assert run(['git','-C',source,'diff','--quiet','HEAD','--','src/math','src/common'])[0]==0
 cc=musl/'bin/musl-gcc';src=source/'src/math';ns=set(abi.read_text().splitlines());drivers=sorted(x.stem for x in src.glob('*.c') if x.stem in ns)
 common=['-O2',f'-ffile-prefix-map={source}=.','-fno-builtin','-fPIC','-I'+str(source/'src/common')];rc,_,e=run([cc,*common,'-c',source/'src/common/mtest.c','-o',out/'mtest.o']);assert not rc,e
 def check(name):
  d=out/name;d.mkdir();worker=d/'driver.o';binary=d/'chosen';mods=['musl-static','velc-static','musl-dynamic','velc-dynamic'];record={'outcomes':{}};status=record['outcomes']
  rc,_,err=run([cc,*common,'-c',src/(name+'.c'),'-o',worker]);
  if rc:record['phase']='compile';return name,record
  und=run(['nm','-u',worker])[1].splitlines();record['test_calls_named_export']=any(s.split()[-1]==name for s in und)
  record['objects']={'application':sha(worker),'support':sha(out/'mtest.o')};objects=[worker,out/'mtest.o'];static=d/'reference';candidate=d/'candidate';pie=d/'pie';objmap=d/'product.map'
  stages=[('musl-static',[cc,'-static','-no-pie',*objects,'-lm','-o',static],static),('velc-static',['ld','-static','-z','noexecstack','-Map='+str(objmap),'-o',candidate,core/'crt1.o',*objects,core/'libvelc.a'],candidate),('pie',[cc,'-pie','-Wl,--dynamic-linker,'+str(binary),*objects,'-lm','-o',pie],pie)]
  def testimage(mode,image,provider=None):
   if provider:
    if binary.is_symlink():binary.unlink()
    binary.symlink_to(provider)
    assert 'Requesting program interpreter: '+str(binary) in run(['readelf','-lW',image])[1]
   else:
    assert not run(['nm','-u',image])[1].strip()
    assert not re.search(r'\b(?:INTERP|DYNAMIC)\b',run(['readelf','-lW',image])[1])
   code,stdout,stderr=run([image],d);text=stdout+stderr
   (d/(mode+'.log')).write_text(text)
   diagnostic_hash=hashlib.sha256(text.encode()).hexdigest()
   status[mode]={'phase':'ran','rc':code,'diagnostic_lines':len(text.splitlines()),'success':code==0 and not text,'elf_sha256':sha(image),'diagnostic_sha256':diagnostic_hash}
  for mode,cmd,image in stages:
   code,stdout,stderr=run(cmd);(d/(mode+'.link')).write_text(stdout+stderr)
   if code:
    for k in ([mode] if mode!='pie' else mods[-2:]):status[k]={'phase':'link','unresolved':sorted(set(re.findall(r"undefined reference to .([^']+)'",stdout+stderr))),'success':False}
   elif mode!='pie':testimage(mode,image)
   else:
    for key,prov in [('musl-dynamic',musl/'lib/libc.so'),('velc-dynamic',core/'libc.so')]:testimage(key,image,prov)
  record['phase']='complete';record['pass_all']=len(status)==4 and all(v['success'] for v in status.values()) and record['test_calls_named_export'];return name,record
 with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:cases=dict(pool.map(check,drivers))
 assert len(cases)==len(drivers)>0
 payload=dict(reference_commit=PIN,candidate_archive_sha256=sha(core/'libvelc.a'),candidate_interpreter_sha256=sha(core/'libc.so'),selected_population='All unmodified src/math/*.c whose basename is recorded in candidate static ABI inventory; math driver use of the named symbol checked in its single shared application object.',population=drivers,all_unimplemented_or_nonmatching=sorted({x.stem for x in src.glob('*.c')}-set(drivers)),cases=cases)
 # A known accepted diagnostic is not a silent pass. The original pow.c driver prints
 # 24 'X ' exception comparisons and returns 0 even on pinned musl. Match exact
 # signatures and exits on both runtimes; do not discard other diagnostics.
 admitted=json.loads(Path(__file__).with_name('reference.json').read_text())
 assert sorted(drivers)==sorted(admitted['population']), 'new/removed math drivers need a new disposition'
 for n,r in cases.items():
  assert r.get('phase')=='complete' and r.get('test_calls_named_export'),n
  assert set(r['outcomes'])=={'musl-static','velc-static','musl-dynamic','velc-dynamic'},n
  if n=='pow':
   assert all(x['phase']=='ran' and x['rc']==0 and x['diagnostic_lines']==24 and x['diagnostic_sha256']==admitted['pow_diagnostic_sha256'] for x in r['outcomes'].values()),n
  elif n in admitted.get('additional_diagnostics', {}):
   disp=admitted['additional_diagnostics'][n]
   assert all(x['phase']=='ran' and x['rc']==disp.get('rc',0) and x['diagnostic_lines']==disp['lines'] and x['diagnostic_sha256']==disp['sha256'] for x in r['outcomes'].values()),n
  else:assert r.get('pass_all'),n
 payload['silent_four_way_pass_count']=sum(bool(v.get('pass_all')) for v in cases.values())
 payload['additional_reference_diagnostics']=admitted.get('additional_diagnostics',{})
 payload['accepted_reference_diagnostic']={'function':'pow','lines':24,'sha256':admitted['pow_diagnostic_sha256'],'description':'The unmodified upstream driver prints X for these subnormal exception differences on the reference as well as the candidate; not a clean result.'}
 (out/'report.json').write_text(json.dumps(payload,indent=2)+'\n');print('selected',len(drivers),'named four-way pass',sum(bool(v.get('pass_all')) for v in cases.values()))
 for m in ['musl-static','velc-static','musl-dynamic','velc-dynamic']:print(m,sum(bool(v.get('outcomes',{}).get(m,{}).get('success')) for v in cases.values()))
 for n,v in cases.items():
  if not v.get('pass_all'):print('gap',n,[(m,t.get('phase'),t.get('rc'),t.get('diagnostic_lines'),t.get('unresolved')) for m,t in v.get('outcomes',{}).items() if not t.get('success')],flush=True)
 print(f"PASS raw upstream math: {payload['silent_four_way_pass_count']} silent drivers, {1+len(payload['additional_reference_diagnostics'])} identical reference-diagnostic drivers; each static and same-PIE native")
if __name__=='__main__':main()
