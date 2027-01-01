import os
from pathlib import Path
import sys
import tempfile

# Reuse the pinned static A/A harness; keep this driver independent of the survey workload list.
step = Path(sys.argv.pop()).resolve()
import importlib.util
spec = importlib.util.spec_from_file_location('paired', Path(__file__).with_name('compare-paired.py'))
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
root, run, bind = p.root, p.run, p.bind
src = Path(__file__).resolve().parent
print('AB_MACHINE', p.arch, p.cpu)
with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    Path('empty.c').write_text('int main(void) { return 0; }\n')
    bind('empty.c', 'abcm', [], ['wcsstr'])
    print('AB_ELF', 'wcsstr', *[s.strip() for s in run('size', 'a', 'b', 'c', 'm').splitlines()[1:]], sep='\t')
    for padding in (0,112):
        label = f'short-entry-pad{padding}'
        pad = []
        if padding:
            Path('pad.S').write_text(f'.text\n.space {padding}\n.section .note.GNU-stack,""\n')
            run('gcc','-c','pad.S','-o','pad.o'); pad=['pad.o']
        bind(root/'benches/wcsstr-short/matrix.c','abcm',pad)
        if not padding:
            libs = p.libs[:]
            p.libs[:2] = [step,step]
            bind(root/'benches/wcsstr-short/matrix.c','st',pad)
            p.libs[:] = libs
            for name in 'ascm':
                print('ENTRY',name,run('objdump','-dC','--disassemble=wcsstr',name))
                for line in run('nm','-nS',name).splitlines():
                    if any(x in line for x in ('wide10first_tail','wide11first_short','wide14substring_long')):
                        print('AB_SYM',name,line)
                        print(run('objdump','-dC','--disassemble='+line.split()[-1],name))
        shape2=[]
        for i in range(12):
            names = 'abcm'
            order = ''.join(names[(i+j)%4] for j in (0,1,3,2))
            rows = {e: tuple(map(int,run('./'+e,'2').split())) for e in order}
            assert len({r[1:] for r in rows.values()})==1
            shape2.append('/'.join(f'{rows[e][0]/rows[e][1]:.6f}' for e in names))
        print('AB_NS',label,'wcsstr/shape2',*shape2)
        bind(src/'short-entry.c','abcm',pad)
        cases = run('./a').splitlines()
        assert len(cases)==56 and all(run('./'+e).splitlines()==cases for e in 'bcm')
        samples={k:[] for k in cases}
        for i in range(12):
            rows={}
            for e in (names[(i+j)%4] for j in (0,1,3,2)):
                rows[e]={k:int(ns)/int(calls) for k,ns,calls in (s.split() for s in run('./'+e,'time').splitlines())}
            for k in cases:
                samples[k].append('/'.join(f'{rows[e][k]:.6f}' for e in names))
        for k in cases: print('AB_NS',label,k,*samples[k])
os.chdir(root)
p.timing('wide-shapes',src/'wide-shapes.c',178,expand=True)
p.timing('wide-shapes-pad112',src/'wide-shapes.c',178,expand=True,padding=112)
print('AB_DONE', p.arch)
