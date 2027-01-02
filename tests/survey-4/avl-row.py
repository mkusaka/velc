import importlib.util
from pathlib import Path
import os
import tempfile

here=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('paired',here/'compare-paired.py')
p=importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('AVL_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'avl-pad{pad}',here/'avl-row.c',7,expand=True,padding=pad)
    p.timing(f'survey-4-pad{pad}',here/'expanded.c',70,expand=True,padding=pad)
with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    p.bind(here/'avl-row.c','abcm',[])
    for side in 'ac':
        for raw,name in zip(p.run('nm','-nS',side).splitlines(),p.run('nm','-nSC',side).splitlines()):
            if name.endswith((' tsearch',' tdelete')) or any('velc_avl::'+fn in name for fn in ('erase','insert','repair','rotate')):
                print('AVL_ASM',side,name)
                print(p.run('objdump','-dC','--disassemble='+raw.split()[-1],side))
    os.chdir(p.root)
