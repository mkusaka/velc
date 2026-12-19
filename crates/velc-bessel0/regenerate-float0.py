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
 name='j0f'
 p=(m/'src/math/j0f.c').read_text()
 p=p.replace('#include "libm.h"', '#include "libm.h"\nextern unsigned bessel0_band32(unsigned);')
 for prefix in ('p','q'):
  old=(f'if      (ix >= 0x41000000){{p = {prefix}R8; q = {prefix}S8;}}\n'
       f'\telse if (ix >= 0x409173eb){{p = {prefix}R5; q = {prefix}S5;}}\n'
       f'\telse if (ix >= 0x4036d917){{p = {prefix}R3; q = {prefix}S3;}}')
  assert p.count(old)==1
  p=p.replace(old,(f'unsigned slot = bessel0_band32(ix);\n'
       f'\tif      (slot == 3){{p = {prefix}R8; q = {prefix}S8;}}\n'
       f'\telse if (slot == 2){{p = {prefix}R5; q = {prefix}S5;}}\n'
       f'\telse if (slot == 1){{p = {prefix}R3; q = {prefix}S3;}}'))
 q=d/'j0.c'; q.write_text(p)
 cmd=subprocess.check_output(['make','-nB','obj/src/math/j0f.lo'],cwd=b,text=True).splitlines()[-1]
 args=shlex.split(cmd);i=args.index('-c')
 out=d/'j0.S'
 subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
 s=out.read_text()
 s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lvelc_bessel0f_'+x[1],s)
 s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
 s=s.replace('bessel0_band32@PLT','{band}')
 s=re.sub(r'\bcommon\b','.Lvelc_bessel0f_common',s)
 s=re.sub(r'\b([pq][RS][2358])\b', lambda m:'.Lvelc_bessel0f_'+m[1],s)
 assert s.count('call\t{band}')==2
 print(s,end='')
