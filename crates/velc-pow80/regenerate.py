#!/usr/bin/env python3
import re,shlex,subprocess,sys,tempfile
from pathlib import Path
m,b=(Path(x).resolve() for x in sys.argv[1:])
with tempfile.TemporaryDirectory() as t:
 d=Path(t)
 p=(m/'src/math/powl.c').read_text()
 p=p.replace('#include "libm.h"','#include "libm.h"\nstruct split80 {long scale,slot;};\nextern struct split80 pow80_split(long);')
 a=p.index('\tif (e < 0)\n\t\ti = 0;')
 z=p.index('\tw = A[e];',a)
 p=p[:a]+'\tstruct split80 plan = pow80_split(e);\n\ti = plan.scale;\n\te = plan.slot;\n'+p[z:]
 for name in ('powl','__polevll'):
  src=p if name=='powl' else (m/'src/math/__polevll.c').read_text()
  q=d/(name+'.c');q.write_text(src)
  cmd=subprocess.check_output(['make','-nB','obj/src/math/'+name+'.lo'],cwd=b,text=True).splitlines()[-1]
  args=shlex.split(cmd);i=args.index('-c')
  out=d/(name+'.S')
  subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
  s=out.read_text()
  s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lpow80_'+name.strip('_')+'_'+x[1],s)
  s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
  s=s.replace('pow80_split@PLT','{split}')
  for local in ('__polevll','__p1evll'):
   s=re.sub(r'^\s*\.globl\s+'+local+r'\s*$', '',s,flags=re.M)
   s=s.replace(local+'@PLT','.Lpow80'+local).replace(local,'.Lpow80'+local).replace('.Lpow80.Lpow80','.Lpow80')
  s=re.sub(r"movsx(\s+r\w+,\s+e\w+)", r"movsxd\1",s)
  print(s,end='')
