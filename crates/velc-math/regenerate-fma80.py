#!/usr/bin/env python3
"""Run with the pinned musl source and configured GCC build directories."""
from pathlib import Path
import re, shlex, subprocess, sys, tempfile
m,b=(Path(s).resolve() for s in sys.argv[1:])
with tempfile.TemporaryDirectory() as work:
    d=Path(work)
    s=(m/'src/math/fmal.c').read_text()
    s=s.replace('#include "libm.h"','#include "libm.h"\nextern int fma80_spread(int,int,int);')
    s=s.replace('spread = ex + ey - ez;','spread = fma80_spread(ex, ey, ez);')
    (d/'port.c').write_text(s)
    cmd=subprocess.check_output(['make','-nB','obj/src/math/fmal.lo'],cwd=b,text=True).splitlines()[-1]
    a=shlex.split(cmd); i=a.index('-c')
    subprocess.run(a[:i]+['-I'+str(m/'src/math'),'-S','-masm=intel','-o',str(d/'generated.S'),str(d/'port.c')],cwd=b,check=True)
    s=(d/'generated.S').read_text()
s=re.sub(r'\.L(C?\d+)\b',r'.Lfma80_\1',s)
s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
print('/* Native binary80 Dekker algorithm; see LICENSE-FMA80 and source hash. */\n'+s.replace('fma80_spread@PLT','{spread}'),end='')
