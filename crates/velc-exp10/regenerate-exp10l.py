#!/usr/bin/env python3
import re,shlex,subprocess,sys,tempfile
from pathlib import Path
m,b=(Path(x).resolve() for x in sys.argv[1:])
with tempfile.TemporaryDirectory() as t:
 d=Path(t);p=(m/'src/math/exp10l.c').read_text()
 p=p.replace('#include "libm.h"','#include "libm.h"\nextern int velc_exp10l_slot(int);')
 p=p.replace('(int)n+15','velc_exp10l_slot((int)n)')
 (d/'port.c').write_text(p)
 cmd=subprocess.check_output(['make','-nB','obj/src/math/exp10l.lo'],cwd=b,text=True).splitlines()[-1]
 a=shlex.split(cmd);i=a.index('-c')
 subprocess.run(a[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(d/'out.S'),str(d/'port.c')],cwd=b,check=True)
 s=(d/'out.S').read_text()
s=re.sub(r'\.L(C?\d+)\b',r'.Lexp10l_\1',s)
s=re.sub(r'movsx(\s+r\w+,\s+e\w+)',r'movsxd\1',s)
s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
print(s.replace('velc_exp10l_slot@PLT','{slot}'),end='')
