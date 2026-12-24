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
 p=(m/'src/math/jn.c').read_text()
 p=p.replace('#include "libm.h"', '#include "libm.h"\nextern int besseln_nm1(int);\nextern unsigned besseln_phase(int);')
 old='''if (n < 0) {
		nm1 = -(n+1);
		x = -x;
		sign ^= 1;
	} else
		nm1 = n-1;'''
 assert p.count(old)==1
 p=p.replace(old,'''nm1 = besseln_nm1(n);
	if (n < 0) {
		x = -x;
		sign ^= 1;
	}''')
 old='''if (n < 0) {
		nm1 = -(n+1);
		sign = n&1;
	} else {
		nm1 = n-1;
		sign = 0;
	}'''
 assert p.count(old)==1
 p=p.replace(old,'''nm1 = besseln_nm1(n);
	sign = n < 0 ? n&1 : 0;''')
 assert p.count('switch(nm1&3)')==2
 p=p.replace('switch(nm1&3)', 'switch(besseln_phase(nm1))')
 q=d/'jn.c'; q.write_text(p)
 cmd=subprocess.check_output(['make','-nB','obj/src/math/jn.lo'],cwd=b,text=True).splitlines()[-1]
 args=shlex.split(cmd);i=args.index('-c')
 out=d/'jn.S'
 subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
 s=out.read_text()
 s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lvelc_besseln_'+x[1],s)
 s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
 s=s.replace('besseln_nm1@PLT','{nm1}').replace('besseln_phase@PLT','{phase}')
 s=re.sub(r'movsx(\s+r\w+,\s+DWORD PTR)',r'movsxd\1',s)
 assert s.count('call\t{nm1}')==2 and s.count('call\t{phase}')==2
 print(s,end='')
