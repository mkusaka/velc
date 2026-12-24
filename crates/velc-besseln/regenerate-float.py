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
 p=(m/'src/math/jnf.c').read_text()
 p=p.replace('#include "libm.h"', '#include "libm.h"\nextern int besseln_nm1(int);\nextern int besselnf_tiny(int);\nextern int besselnf_sign(int,int);')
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
 old='if (nm1 > 8)  /* underflow */\n\t\t\t\tnm1 = 8;'
 assert p.count(old)==1
 p=p.replace(old,'nm1 = besselnf_tiny(nm1);')
 p=p.replace('sign &= n;', 'sign = besselnf_sign(n,sign);').replace('sign = n < 0 ? n&1 : 0;', 'sign = besselnf_sign(n,n < 0);')
 q=d/'jnf.c'; q.write_text(p)
 cmd=subprocess.check_output(['make','-nB','obj/src/math/jnf.lo'],cwd=b,text=True).splitlines()[-1]
 args=shlex.split(cmd);i=args.index('-c')
 out=d/'jn.S'
 subprocess.run(args[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(out),str(q)],cwd=b,check=True)
 s=out.read_text()
 s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lvelc_besselnf_'+x[1],s)
 s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
 s=s.replace('besseln_nm1@PLT','{nm1}').replace('besselnf_tiny@PLT','{tiny}').replace('besselnf_sign@PLT','{sign}')
 s=re.sub(r'movsx(\s+r\w+,\s+DWORD PTR)',r'movsxd\1',s)
 assert s.count('call\t{nm1}')==2 and s.count('call\t{tiny}')==1 and s.count('call\t{sign}')==2
 print(s,end='')
