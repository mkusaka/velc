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
 name='j1'
 p=(m/'src/math/j1.c').read_text()
 p=p.replace('#include "libm.h"', '#include "libm.h"\nextern unsigned bessel0_band(unsigned);\nextern uint64_t bessel1_signed(uint64_t, int);')
 for prefix in ('p','q'):
  old=(f'if      (ix >= 0x40200000){{p = {prefix}r8; q = {prefix}s8;}}\n'
       f'\telse if (ix >= 0x40122E8B){{p = {prefix}r5; q = {prefix}s5;}}\n'
       f'\telse if (ix >= 0x4006DB6D){{p = {prefix}r3; q = {prefix}s3;}}')
  assert p.count(old)==1
  p=p.replace(old,(f'unsigned slot = bessel0_band(ix);\n'
       f'\tif      (slot == 3){{p = {prefix}r8; q = {prefix}s8;}}\n'
       f'\telse if (slot == 2){{p = {prefix}r5; q = {prefix}s5;}}\n'
       f'\telse if (slot == 1){{p = {prefix}r3; q = {prefix}s3;}}'))
 old='if (sign)\n\t\tcc = -cc;'
 assert p.count(old)==1
 p=p.replace(old,'cc = asdouble(bessel1_signed(asuint64(cc), sign));')
 q=d/'j1.c'; q.write_text(p)
 cmd=subprocess.check_output(['make','-nB','obj/src/math/j1.lo'],cwd=b,text=True).splitlines()[-1]
 args=shlex.split(cmd);i=args.index('-c')
 out=d/'j1.S'
 subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
 s=out.read_text()
 s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lvelc_bessel1_'+x[1],s)
 s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
 s=s.replace('bessel0_band@PLT','{band}').replace('bessel1_signed@PLT','{sign}')
 s=re.sub(r'\bcommon\b','.Lvelc_bessel1_common',s)
 assert s.count('call\t{band}')==2
 print(s,end='')
