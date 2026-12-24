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
 name='j1f'
 p=(m/'src/math/j1f.c').read_text()
 p=p.replace('#include "libm.h"', '#include "libm.h"\nextern unsigned bessel0_band32(unsigned);\nextern uint64_t bessel1f_phase(uint64_t, int, int, unsigned);')
 for prefix in ('p','q'):
  old=(f'if      (ix >= 0x41000000){{p = {prefix}r8; q = {prefix}s8;}}\n'
       f'\telse if (ix >= 0x409173eb){{p = {prefix}r5; q = {prefix}s5;}}\n'
       f'\telse if (ix >= 0x4036d917){{p = {prefix}r3; q = {prefix}s3;}}')
  assert p.count(old)==1
  p=p.replace(old,(f'unsigned slot = bessel0_band32(ix);\n'
       f'\tif      (slot == 3){{p = {prefix}r8; q = {prefix}s8;}}\n'
       f'\telse if (slot == 2){{p = {prefix}r5; q = {prefix}s5;}}\n'
       f'\telse if (slot == 1){{p = {prefix}r3; q = {prefix}s3;}}'))
 old='if (sign)\n\t\tcc = -cc;'
 assert p.count(old)==1
 p=p.replace(old,'cc = asdouble(bessel1f_phase(asuint64(cc), y1, sign, 2));')
 for phase,lane in enumerate(('s','ss')):
  old='if (y1)\n' + ('\t\t' if lane=='s' else '\t\t\t\t') + f'{lane} = -{lane};'
  assert p.count(old)==1,(lane,old)
  p=p.replace(old,f'{lane} = asdouble(bessel1f_phase(asuint64({lane}), y1, sign, {phase}));')
 q=d/'j1f.c'; q.write_text(p)
 cmd=subprocess.check_output(['make','-nB','obj/src/math/j1f.lo'],cwd=b,text=True).splitlines()[-1]
 args=shlex.split(cmd);i=args.index('-c')
 out=d/'j1.S'
 subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
 s=out.read_text()
 s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lvelc_bessel1f_'+x[1],s)
 s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
 s=s.replace('bessel0_band32@PLT','{band}').replace('bessel1f_phase@PLT','{sign}')
 s=re.sub(r'\bcommon\b','.Lvelc_bessel1f_common',s)
 s=re.sub(r'\b([pq][rs][2358])\b', lambda m:'.Lvelc_bessel1f_'+m[1],s)
 assert s.count('call\t{band}')==2 and s.count('call\t{sign}')==3
 print(s,end='')
