import importlib.util
import os
from pathlib import Path
from shutil import which
import subprocess
import tempfile

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('PATH_MACHINE',p.arch,p.cpu)
with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    Path('files').mkdir()
    Path('input').touch()
    p.bind(here/'realpath-matrix.c','abcm',[])
    print(p.run('size','a','c','m'))
    for side in 'acm':
        if which('strace'):
            r = subprocess.run(['strace','-qq','-e','trace=getcwd,readlink,readlinkat','./'+side,'trace'],capture_output=True,text=True,check=True,timeout=30)
            print('PATH_CALLS',side,[sum(line.startswith(n+'(') for line in r.stderr.splitlines()) for n in ('getcwd','readlink','readlinkat')])
    for side in 'ac':
        for line in p.run('nm','-nS',side).splitlines():
            if line.endswith(' realpath') or '4path7resolve' in line:
                print('PATH_ASM',side,line)
                print(p.run('objdump','-dC','--disassemble='+line.split()[-1],side))
os.chdir(p.root)
for pad in (0,112):
    p.timing(f'realpath-pad{pad}',here/'realpath-matrix.c',12,expand=True,padding=pad)
print('PATH_DONE',p.arch)
