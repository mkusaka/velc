#!/usr/bin/env python3
import re,shlex,subprocess,sys,tempfile
from pathlib import Path
m,b=(Path(x).resolve() for x in sys.argv[1:])
with tempfile.TemporaryDirectory() as t:
 d=Path(t)
 p=(m/'src/math/tgammal.c').read_text()
 p=p.replace('#include "libm.h"', '#include "libm.h"\nextern unsigned gamma80_degree(unsigned);')
 tables=(('P',7),('Q',8),('S',8),('SN',8),('STIR',8))
 for tag,(table,degree) in enumerate(tables):
  old=f', {table}, {degree})'
  assert p.count(old)==1, old
  p=p.replace(old,f', {table}, gamma80_degree({tag}))')
 for name in ('tgammal','__polevll'):
  src=p if name=='tgammal' else (m/'src/math/__polevll.c').read_text().split('/*\n * Polynomial evaluator:\n *  x^n')[0]+'#endif\n'
  q=d/(name+'.c');q.write_text(src)
  cmd=subprocess.check_output(['make','-nB','obj/src/math/'+name+'.lo'],cwd=b,text=True).splitlines()[-1]
  args=shlex.split(cmd);i=args.index('-c')
  out=d/(name+'.S')
  subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
  s=out.read_text()
  s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lgamma80_'+name.strip('_')+'_'+x[1],s)
  s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
  s=s.replace('gamma80_degree@PLT','{degree}')
  for local in ('__polevll','stirf'):
   s=re.sub(r'^\s*\.globl\s+'+local+r'\s*$', '',s,flags=re.M)
   s=s.replace(local+'@PLT','.Lgamma80'+local).replace(local,'.Lgamma80'+local).replace('.Lgamma80.Lgamma80','.Lgamma80')
  s=re.sub(r"movsx(\s+r\w+,\s+e\w+)", r"movsxd\1",s)
  if name=='tgammal':
   assert s.count('call\t{degree}')==len(tables)
   for table,degree in tables:
    assert re.search(r'\.size\s+'+table+r',\s*'+str(16*(1+degree))+r'\b',s), table
  print(s,end='')
