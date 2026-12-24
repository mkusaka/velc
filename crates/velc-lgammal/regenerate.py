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
 for name in ('lgammal',):
  p=(m/f'src/math/{name}.c').read_text()
  p=p.replace('#include "libm.h"', '#include "libm.h"\nextern unsigned lgammal_tag(uint64_t, uint16_t);')
  body='uint32_t ix = (u.i.se & 0x7fffU)<<16 | u.i.m>>48;\n\tint sign = u.i.se >> 15;'
  assert p.count(body)==1
  p=p.replace(body,'uint32_t tag = lgammal_tag(u.i.m, u.i.se);\n\tuint32_t ix = tag & 0x7fffffff;\n\tint sign = tag >> 31;')
  q=d/(name+'.c'); q.write_text(p)
  cmd=subprocess.check_output(['make','-nB','obj/src/math/'+name+'.lo'],cwd=b,text=True).splitlines()[-1]
  args=shlex.split(cmd);i=args.index('-c')
  out=d/(name+'.S')
  subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
  s=out.read_text()
  s=re.sub(r'\.L(C?\d+)\b',lambda x:'.L'+name+'_'+x[1],s)
  s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
  s=s.replace('lgammal_tag@PLT','{tag}')
  for old,new in {'__sinl':'__velc_lgammal_sin','__cosl':'__velc_lgammal_cos'}.items():
   s=re.sub(r'\b'+old+r'\b',new,s)
  s=re.sub(r'movsx(\s+r\w+,\s+DWORD PTR)',r'movsxd\1',s)
  assert s.count('call\t{tag}')==1
  print(s,end='')
