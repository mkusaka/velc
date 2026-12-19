#!/usr/bin/env python3
import re,shlex,subprocess,sys,tempfile
from pathlib import Path
build=Path(sys.argv[1]).resolve()
recover=Path(__file__).with_name('recover-source.c')
with tempfile.TemporaryDirectory() as t:
 d=Path(t)
 cmd=subprocess.check_output(['make','-nB','obj/src/complex/cpowl.lo'],cwd=build,text=True).splitlines()[-1]
 a=shlex.split(cmd);i=a.index('-c')
 for tag,source in [('main',a[-1]),('recover',str(recover))]:
  o=d/(tag+'.S')
  subprocess.run(a[:i]+['-S','-masm=intel','-o',str(o),source],cwd=build,check=True)
  s=o.read_text()
  s=re.sub(r'\.L(C?\d+)\b',lambda m:'.Lcpowl_'+tag+'_'+m[1],s)
  s=''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x))
  s=s.replace('__mulxc3@PLT','.Lcpowl_mul80').replace('velc_mul80','.Lcpowl_mul80')
  s=re.sub(r'^\s*\.globl\s+\.Lcpowl_mul80\s*$', '',s,flags=re.M)
  print(re.sub(r'\bfcomip\b','fucomip',s),end='')
