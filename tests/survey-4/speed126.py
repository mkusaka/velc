"""Replay the prior survey, the added static workloads and a paired loader diagnostic."""
import importlib.util
from pathlib import Path
import os
import sys
import tempfile

here=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('paired',here/'compare-paired.py')
p=importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('SPEED_MACHINE',p.arch,p.cpu)
print(p.run('lscpu'))
print(p.run('gcc','--version').splitlines()[0])
print(p.run('sha256sum',p.musl/'lib/libc.a').strip())
sets=(('slice-survey','tests/slice-survey/bench.c',81,False,False),
      ('survey-3','tests/survey-3/bench.c',188,False,True),
      ('survey-4','tests/survey-4/expanded.c',70,True,False),
      ('extra-122','tests/survey-4/speed122-extra.c',155,True,False),
      ('extra-126','tests/survey-4/speed126-extra.c',36,True,False))
failed=[]
for label,path,count,expand,start in sets:
    for pad in (0,112):
        case=f'{label}-pad{pad}'
        try:
            p.timing(case,p.root/path,count,expand=expand,start=start,padding=pad)
        except Exception as exc:
            failed.append(case)
            print(f'SPEED_FAILED {case}: {type(exc).__name__}: {exc}',file=sys.stderr)
print('SPEED_DONE',p.arch,' '.join(failed))
assert not failed

with tempfile.TemporaryDirectory() as d:
    os.chdir(d)
    try:
        candidate=p.old/'libc.so'
        reference=p.musl/'lib/libc.so'
        loaders=(candidate,candidate,candidate,reference)
        for pad in (0,112):
            Path('pad.S').write_text(f'.text\n.space {pad}\n.section .note.GNU-stack,""\n')
            p.run(p.musl/'bin/musl-gcc','-O2','-fPIC','-fno-builtin','-pie',here/'dlsym-row.c','pad.S','-o','pair')
            cases=[p.run(so,'./pair').splitlines() for so in loaders]
            assert cases.count(cases[0])==4 and len(cases[0])==2, cases
            samples={key:[[] for _ in loaders] for key in cases[0]}
            for round_ in range(12):
                for offset in (0,1,3,2):
                    i=(round_+offset)%4
                    for line in p.run(loaders[i],'./pair','time').splitlines():
                        key,ns,calls=line.split()
                        samples[key][i].append(int(ns)/int(calls))
            for key,rows in samples.items():
                assert all(len(s)==12 for s in rows)
                print('DL_NS',f'dlsym-pad{pad}',key,*('/'.join(f'{x:.6f}' for x in row) for row in zip(*rows)))
    finally:
        os.chdir(p.root)
print('DL_DONE',p.arch)
