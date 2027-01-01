import importlib.util
import os
from pathlib import Path
from shutil import which
import subprocess
import tempfile

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here / 'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
if which('strace'):
    with tempfile.TemporaryDirectory() as d:
        os.chdir(d)
        p.bind(here/'aligned-page.c', 'abcm', [])
        for e in 'acm':
            r = subprocess.run(['strace','-qq','-e','trace=mmap,munmap','./'+e,'trace'], capture_output=True, text=True, check=True, timeout=30)
            print('ALIGN_TRACE',e,len([l for l in r.stderr.splitlines() if l.startswith('mmap(')]),
                  len([l for l in r.stderr.splitlines() if l.startswith('munmap(')]))
    os.chdir(p.root)
for pad in (0,112):
    if os.getenv('FOCUSED'):
        with tempfile.TemporaryDirectory() as d:
            os.chdir(d)
            padding=[]
            if pad:
                Path('pad.S').write_text(f'.text\n.space {pad}\n.section .note.GNU-stack,""\n')
                p.run('gcc','-c','pad.S','-o','pad.o'); padding=['pad.o']
            p.bind(here/'aligned-page.c','abcm',padding)
            for e in 'ac':
                plain, dem = (p.run('nm',*flags,e).splitlines() for flags in (('-nS',),('-nSC',)))
                for raw,line in zip(plain,dem):
                    if 'allocator::allocate' in line or 'allocator::retire' in line or 'pool::acquire' in line:
                        print('ALIGN_ASM',pad,e,line)
                        print(p.run('objdump','-dC','--disassemble='+raw.split()[-1],e))
        os.chdir(p.root)
    p.timing(f'aligned-page-pad{pad}',here/'aligned-page.c',20,expand=True,padding=pad)
