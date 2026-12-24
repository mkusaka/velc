#!/usr/bin/env python3
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path
m,b=(Path(x).resolve() for x in sys.argv[1:])
with tempfile.TemporaryDirectory() as t:
 d=Path(t)
 for name in ('lgamma_r','lgammaf_r'):
  p=(m/f'src/math/{name}.c').read_text()
  p=p.replace('#include "libm.h"', '#include "libm.h"\nextern int lgammar_quadrant(int);')
  p=p.replace('n = (n+1)/2;', 'int quarter = lgammar_quadrant(n);\n\tn = (n+1)/2;')
  p=p.replace('switch (n)', 'switch (quarter)')
  q=d/(name+'.c'); q.write_text(p)
  cmd=subprocess.check_output(['make','-nB','obj/src/math/'+name+'.lo'],cwd=b,text=True).splitlines()[-1]
  args=shlex.split(cmd);i=args.index('-c')
  out=d/(name+'.S')
  subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
  s=out.read_text()
  s=re.sub(r'\.L(C?\d+)\b',lambda x:'.L'+name+'_'+x[1],s)
  s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
  s=s.replace('lgammar_quadrant@PLT','{quadrant}')
  for old,new in {'__sin':'__velc_gamma_sin','__cos':'__velc_gamma_cos','__sindf':'__velc_lgamma_sindf','__cosdf':'__velc_lgamma_cosdf'}.items():
   s=re.sub(r'\b'+old+r'\b',new,s)
  s=re.sub(r'movsx(\s+r\w+,\s+DWORD PTR)',r'movsxd\1',s)
  assert s.count('call\t{quadrant}')==1
  print(s,end='')
