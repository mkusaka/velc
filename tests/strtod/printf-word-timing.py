#!/usr/bin/env python3
from collections import defaultdict
import os
from pathlib import Path
import shutil
import statistics
import subprocess as sp
import tempfile


def run(*args):
    return sp.check_output([str(a) for a in args], env={'LC_ALL':'C','PATH':os.environ['PATH']},
                           text=True, timeout=45)


def quantile(s):
    q = statistics.quantiles(s, method='inclusive')
    return [round(x,3) for x in q]


source=Path('tests/strtod/printf-word-timing.c').resolve()
musl=Path(os.environ['MUSL']).resolve()
base,trial=(Path(os.environ[k]).resolve() for k in ('PRIOR','SDK'))
if (trial/'lib/crt1.o').exists(): trial /= 'lib'
libs={'base':base,'trial':trial,'musl':musl/'lib'}
cc=os.environ.get('CC','gcc')
gccdirs=[Path(run(cc,'-print-file-name='+n).strip()) for n in ('libgcc.a','libgcc_eh.a')]
include=run(cc,'-print-file-name=include').strip()
cases=set('buffer/string buffer/limit buffer/positional buffer/null buffer/wide buffer/integer buffer/float buffer/count buffer/escaped file/string file/positional'.split())
os.sched_setaffinity(0,{max(os.sched_getaffinity(0))})
losses=[]
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    run(cc,'-std=c11','-O2','-fno-builtin','-fno-lto','-fno-pie','-nostdinc','-Wall','-Wextra','-Werror',
        '-isystem',musl/'include','-isystem',include,'-c',source,'-o','guard.o')
    for i,flags in enumerate(((),('--sort-section=name','--section-start=.text=0x402020'))):
        for tag,lib in libs.items():
            archive=next(lib/a for a in ('libvelc.a','libc.a') if (lib/a).exists())
            run('ld','-static','--build-id=none','-z','noexecstack',*flags,'-o',tag,
                '-Map',tag+'.map',lib/'crt1.o','guard.o','--start-group',archive,*gccdirs,'--end-group')
            loaded=[Path(l.split()[1]).resolve() for l in Path(tag+'.map').read_text().splitlines()
                    if l.startswith('LOAD ') and Path(l.split()[1]).name in ('libvelc.a','libc.a','crt1.o')]
            assert set(loaded)=={archive.resolve(),(lib/'crt1.o').resolve()},(tag,loaded)
            assert 'INTERP' not in run('readelf','-lW',tag)
            assert run('./'+tag)==''
        shutil.copy2('base','aa'); assert Path('aa').read_bytes()==Path('base').read_bytes()
        order=['base','trial','musl','aa']; rows=defaultdict(list)
        for j in range(48):
            if j==24: order.reverse()
            r={}
            for tag in order:
                r[tag]={}
                for l in run('./'+tag,'time').splitlines():
                    k,ns,n=l.split(); r[tag][k]=int(ns)/int(n)
                assert r[tag].keys()==cases,(tag,r[tag].keys(),cases)
            for case,b in r['base'].items():
                v,m,a=(r[t][case] for t in ('trial','musl','aa'))
                rows[case].append((b,v,m,a,v/b,a/b,v-b))
            order.append(order.pop(0))
        for case,r in rows.items():
            b,v,m,a,vb,ab,delta=zip(*r)
            if statistics.median(vb)>1.05 and statistics.median(delta)>1:
                losses.append((i,case,quantile(vb),quantile(delta),quantile(ab)))
            print('PRINTF-NS',os.uname().machine,i,case,'b/v/m/aa',
                  *(round(statistics.median(t),3) for t in (b,v,m,a)),
                  'v/b',*quantile(vb),'AA',*quantile(ab),'delta',*quantile(delta),flush=True)

assert not losses, losses
print("PASS both native layouts under the joint timing gate")
