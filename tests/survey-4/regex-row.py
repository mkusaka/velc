from pathlib import Path
import importlib.util
import os
import tempfile

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('REGEX_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'regex-pad{pad}',here/'regex-row.c',10,expand=True,padding=pad)
    if os.getenv('REGEX_FULL'):
        p.timing(f'extra-122-pad{pad}',here/'speed122-extra.c',155,expand=True,padding=pad)
with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    r=p.run
    def trace(*args):
        if args[0]=='gcc':
            if '-c' in args:
                args+=('-DCOUNT_ALLOC',)
            else:
                args+=('-Wl,--wrap=malloc,--wrap=realloc',)
        return r(*args)
    p.run=trace
    p.bind(here/'regex-row.c','abcm',[])
    for e in 'acm':
        print('REGEX_ALLOC',e,p.run('./'+e).replace('\n','; '))
    for e in 'ac':
        for raw, dem in zip(r('nm','-nS',e).splitlines(),r('nm','-nSC',e).splitlines()):
            if 'parallel::run' in dem:
                print('REGEX_ASM',e,dem)
                print(r('objdump','-dC','--disassemble='+raw.split()[-1],e))
os.chdir(p.root)
