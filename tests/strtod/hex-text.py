from bisect import bisect_right
from collections import Counter, defaultdict
from pathlib import Path
import os, platform, shutil, statistics, struct, subprocess as sp


def run(*args):
    return sp.check_output([str(a) for a in args])


root = Path.cwd()
arch = platform.machine()
assert arch in ('aarch64', 'x86_64')
base, candidate = (Path(os.environ[k]) for k in ('PRIOR','SDK'))
musl = Path(os.environ['MUSL'])
if arch == 'aarch64': candidate /= 'lib'
if os.environ.get('HEX_BASELINE') == '1': candidate = base
source = root/'tests/strtod/hex-text.c'
os.sched_setaffinity(0, {max(os.sched_getaffinity(0))})
cpuname = next((r for r in Path('/proc/cpuinfo').read_text().splitlines() if r.startswith(('model name','CPU part'))), platform.machine())
print('CPU', arch, cpuname, os.sched_getaffinity(0), flush=True)
work = Path(os.environ['HEX_WORK'])
os.chdir(work)
cc = os.environ.get('CC','cc')
include = run(cc,'-print-file-name=include').decode().strip()
libgcc = run(cc,'-print-libgcc-file-name').decode().strip()
run(cc,'-std=c11','-O2','-ffreestanding','-fno-builtin','-fno-pie','-nostdinc','-isystem',musl/'include','-isystem',include,'-Wall','-Wextra','-Werror','-c',source,'-o','bench.o')
Path('empty.c').write_text('int main(void) { return 0; }\n')
run(cc,'-O2','-ffreestanding','-fno-builtin','-fno-pie','-c','empty.c','-o','empty.o')


def link(tag, lib, obj, layout=(), symbol=()):
    archive = 'libc.a' if arch == 'aarch64' or lib == musl/'lib' else 'libvelc.a'
    tail = ('--start-group',lib/archive,libgcc,'--end-group') if arch == 'aarch64' else (lib/archive,)
    run('ld','-static','-z','noexecstack','--build-id=none',*layout,*symbol,'-o',tag,lib/'crt1.o',obj,*tail)


def quartile(v):
    q = statistics.quantiles(v,n=4,method='inclusive')
    return tuple(round(x,3) for x in q)


def profile(tag, name, which, case):
    symbols=[]
    for row in run('nm','-nSC',tag).decode().splitlines():
        fields=row.split(maxsplit=3)
        if len(fields)==4 and fields[2] in 'TtWw':
            start,size=(int(x,16) for x in fields[:2])
            if size: symbols.append((start,start+size,fields[3]))
    symbols.sort()
    starts=[v[0] for v in symbols]
    code,count=Counter(),Counter()
    for ip, in struct.iter_unpack('<Q',run('./'+tag,str(which),str(case))):
        i=bisect_right(starts,ip)-1
        label=symbols[i][2] if i>=0 and ip<symbols[i][1] else 'unresolved'
        count[label]+=1; code[ip,label]+=1
    assert count.total() == 1536
    print('PROFILE',tag,name,case,count.most_common(9),flush=True)
    for (ip,label),n in code.most_common(12):
        ins=run('objdump','-d','--no-show-raw-insn',f'--start-address={ip}',f'--stop-address={ip+32}',tag).decode()
        print('IP',tag,name,case,hex(ip),n,label,'; '.join(r.strip() for r in ins.splitlines() if '\t' in r)[:200],flush=True)


if os.environ.get('HEX_SEARCH') == '1':
    assert arch == 'x86_64'
    run(cc,'-std=c11','-O2','-ffreestanding','-fno-builtin','-fno-pie','-nostdinc','-isystem',musl/'include','-isystem',include,'-Wall','-Wextra','-Werror','-c',source.with_name('hex-search.c'),'-o','search.o')
    for tag,lib in (('base',base),('trial',candidate),('musl',musl/'lib')):
        link(tag,lib,'search.o')
    bad = 0
    for pc in (0,1):
        for tag in ('trial','musl'):
            with open(tag+'.raw','wb') as out:
                sp.run(['./'+tag,'0','180000',str(pc)],stdout=out,check=True)
        count = 0
        for block in range(180):
            start = block*1000
            # One block is 1,000 inputs, each with 4 modes and 6 entry points.
            if block==0:
                streams = [open(tag+'.raw','rb') for tag in ('trial','musl')]
            a,b = (f.read(1000*24*24) for f in streams)
            assert len(a)==len(b)==1000*24*24
            if a==b: continue
            for off in range(0,len(a),24):
                if a[off:off+24]==b[off:off+24]: continue
                if count < 8:
                    i = start + off//(24*24)
                    row = off//24%24
                    print('SEARCH-DIFF',pc, i, row,*(run('./'+t,i,i+1,pc).decode().splitlines()[row] for t in ('musl','trial','base')),flush=True)
                count += 1
        for f in streams: f.close()
        print('SEARCH',pc, 'rows',180000*24,'different',count,flush=True)
        bad += count
    raise SystemExit(bool(bad))

if os.environ.get('HEX_X87_WRONG') == '1':
    key = 'strtold/short/0'
    for tag,lib in (('base',base),('trial',candidate),('musl',musl/'lib')):
        link(tag,lib,'bench.o')
    a,v,m=(dict(r.split(maxsplit=1) for r in run('./'+t).decode().splitlines())[key] for t in ('base','trial','musl'))
    assert a==m and v.split()[:3]==m.split()[:3] and v.split()[3][:-2]==m.split()[3][:-2]
    assert int(v[-2:],16)==int(m[-2:],16)^0x80
    print('WRONG X87 SUBTRACTION',key,'raw base/negative/musl',a,v,m)
    raise SystemExit(0)

if os.environ.get('HEX_PROFILE_DEC') == '1':
    for tag,lib in (('base',base),('musl',musl/'lib')):
        link(tag,lib,'bench.o')
        for which in range(6):
            for case in (8,9): profile(tag, ('f32','f64','ld','wf32','wf64','wld')[which], which, case)
    raise SystemExit(0)

for j,layout in enumerate(((),('--sort-section=name','--section-start=.text=0x402020'))):
    for tag,lib in (('base',base),('trial',candidate),('musl',musl/'lib')):
        link(tag,lib,'bench.o',layout)
        for name in ('fscanf','sscanf','strtod','strtold','strtof','wcstold','wcstod','wcstof'):
            target=f'{tag}-{name}'
            link(target,lib,'empty.o',layout,('-u',name))
            print('SIZE',j,name,tag,run('size',target).decode().splitlines()[1].split()[0],flush=True)
    shutil.copyfile('base','aa'); shutil.copymode('base','aa')
    assert Path('base').read_bytes()==Path('aa').read_bytes()
    if os.environ.get('HEX_BASELINE')=='1': assert Path('base').read_bytes()==Path('trial').read_bytes()
    obs={t:dict(r.split(maxsplit=1) for r in run('./'+t).decode().splitlines()) for t in ('base','trial','musl','aa')}
    assert obs['base']==obs['aa'] and len(obs['base'])==528
    changes=Counter()
    for key,a in obs['base'].items():
        v,m=obs['trial'][key],obs['musl'][key]
        if a!=m or a!=v:
            for col, label in enumerate(('end','errno','flags','value')):
                orig,new,ref=(r.split()[col] for r in (a,v,m))
                if orig==new==ref: continue
                state='preexisting' if orig==new else 'adopt' if new==ref else 'regression' if orig==ref else 'three-way'
                changes[key.split('/')[0],label,state]+=1
                print('DIFF',j,key,label,state,orig,new,ref,flush=True)
    print('DIFF-SUM',j,dict(changes),flush=True)
    rows=defaultdict(list)
    order=['base','trial','musl','aa']
    grid = os.environ.get('HEX_GRID') == '1'
    decimal = os.environ.get('HEX_DECIMAL') == '1'
    rounds = 64 if decimal else 16
    for i in range(rounds):
        if i==rounds//2: order.reverse()
        batch={t:{} for t in order}
        for t in order:
            for line in run('./'+t,'decimal' if decimal else 'grid' if grid else 'time').decode().splitlines():
                key,ns,n=line.split()
                batch[t][key]=int(ns)/int(n)
        for key in batch['base']:
            b,v,m,a=(batch[t][key] for t in ('base','trial','musl','aa'))
            rows[key].append((b,v,m,a,v/m,v/b,a/b))
        order.append(order.pop(0))
    for key,data in rows.items():
        b,v,m,a,vm,vb,ab=zip(*data)
        print('TIMING',j,key,'ns b/v/m/aa',*(round(statistics.median(x),3) for x in (b,v,m,a)),
              'v/m',*quartile(vm),'v/b',*quartile(vb),'AA',*quartile(ab),flush=True)
    if j==0 and not decimal:
        tags=('base','musl') if os.environ.get('HEX_BASELINE')=='1' else ('base','trial','musl')
        choices=[(i,1) for i in range(6)]+[(0,0),(1,0),(2,0),(2,2),(5,2),(2,8)]
        for tag in tags:
            for e,c in choices:
                profile(tag,('f32','f64','ld','wf32','wf64','wld')[e], e,c)
