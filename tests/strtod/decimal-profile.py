from pathlib import Path
import bisect,collections,os,shutil
assert Path('decimal-profile.c').is_file() and Path('run.py').is_file() and shutil.which('objdump') and shutil.which('nm')
exec(Path('run.py').read_text().split('with tempfile.TemporaryDirectory()')[0])
os.sched_setaffinity(0,{max(os.sched_getaffinity(0))})
link('decimal-profile.c')
for exe in ['v','m']:
 names={}
 for row in run('nm','-SC',exe).splitlines():
  x=row.split(None,3)
  if len(x)==4 and x[2] in 'TtWw':names[int(x[0],16)]=(int(x[1],16),x[-1].replace('velc_strtod::float_parse::','').replace('binary80::workspace::',''))
 start=sorted(names)
 def fun(pc):
  a=start[bisect.bisect_right(start,pc)-1];length,name=names[a]
  return name if a<=pc<a+length else 'other'
 ops={}
 for row in run('objdump','-dC','--no-show-raw-insn',exe).splitlines():
  a,_,b=row.strip().partition(':')
  if a and all(c in '0123456789abcdef' for c in a): ops[int(a,16)]=b.strip()
 for case in ('wide','decimal','exp'):
  pc=[int(x,16) for x in run('./'+exe,case).splitlines()];assert pc
  hist=collections.Counter(map(fun,pc));hot=collections.Counter(pc).most_common(6)
  print('::notice title=profile '+exe+' '+case+'::'+str(len(pc))+' samples '+str(hist.most_common(12))+' hot '+str([(n,hex(a),fun(a),ops.get(a)) for a,n in hot]).replace('%','%25'))
 if exe=='v':
  for a in start:
   size,name=names[a]
   if 'quotient::<' in name or 'one_cmp' in name or name=='numeric':
    calls=[(hex(k-a),v) for k,v in ops.items() if a<=k<a+size and (v.startswith(('call','div','idiv')) or 'cmp' in v and '$0x1ffff' in v)]
    print('::notice title=disassembly::'+name+' '+str(size)+' '+str(calls)[:2900].replace('%','%25'))
