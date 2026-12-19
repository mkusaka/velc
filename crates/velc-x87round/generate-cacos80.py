import re,shlex,subprocess,sys,tempfile
from pathlib import Path
m,b=map(Path,sys.argv[1:])
with tempfile.TemporaryDirectory() as d:
 for n in ('cacosl','cacoshl'):
  a=shlex.split(subprocess.check_output(['make','-nB','obj/src/complex/'+n+'.lo'],cwd=b,text=True).splitlines()[-1]);out=Path(d)/'native.S'
  subprocess.run(a[:a.index('-c')]+['-S','-masm=intel','-o',str(out),str(m/'src/complex'/f'{n}.c')],cwd=b,check=True)
  s=re.sub(r'\.L(C?\d+)\b',lambda x:'.Lvelc_'+n+'_'+x[1],out.read_text())
  print(''.join(x for x in s.splitlines(keepends=True) if not re.search(r'\.file|\.intel_syntax|\.ident|note.GNU-stack',x)),end='')
print('.section .note.GNU-stack,"",@progbits')
