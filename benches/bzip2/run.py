#!/usr/bin/env python3
import argparse,bz2,hashlib,json,os,random,resource,statistics,subprocess,tempfile,time
from pathlib import Path
home=Path(__file__).resolve().parent
def sha(f):
    with open(f,'rb') as s:return hashlib.file_digest(s,'sha256').hexdigest()
p=argparse.ArgumentParser()
for a in ('core','sdk','musl','source'):
    p.add_argument('--'+a,type=lambda s:Path(s).resolve(),required=True)
p.add_argument('--cpu',type=int,default=7)
p.add_argument('--rounds',type=int,default=9)
p.add_argument('--expected-archive')
a=p.parse_args()
assert 7<=a.rounds<=11 and a.cpu not in (3,4,6) and a.cpu in os.sched_getaffinity(0)
pins=dict((name,hs) for hs,name in (l.split() for l in (home/'sources.sha256').read_text().splitlines()))
assert all(sha(a.source/k)==v for k,v in pins.items())
before_archive=sha(a.core/'libvelc.a')
if a.expected_archive:assert a.expected_archive==before_archive
seed=431203
rng=random.Random(seed)
env={'PATH':os.environ['PATH'],'LC_ALL':'C','TZ':'UTC0','VELC_OUT':str(a.core)}
def bench_rows():
    structured=bytearray()
    for i in range(33000):
        structured+=f"2020-06-{1+i%28:02d} stream={i%100:02d} batch={i//37:04d} x={(i*31337)%9000007:07d} payload={('abcXYZ'*4) if i%8 else ('uvwXYZ'*4)}\n".encode()
    mixed=bytearray()
    x=0x92374ba1
    for i in range(1700000):
        x=(1664525*x+1013904223)&0xffffffff
        mixed.append(((x>>24) if i%17<12 else (i>>4))&255)
    return {'structured':bytes(structured),'mixed':bytes(mixed)}
def emit(**r):print(json.dumps(r,sort_keys=True),flush=True)
with tempfile.TemporaryDirectory(prefix='velc-bzip2-bench-') as tmp:
    d=Path(tmp)
    def run(argv,*,timeout=60):
        return subprocess.check_output([str(x) for x in argv],cwd=d,env=env,timeout=timeout,text=True)
    names=['velc-a','velc-b','musl','glibc']
    modules='blocksort huffman crctable randtable compress decompress bzlib bzip2'.split()
    flags=['-O2','-g0','-D_FILE_OFFSET_BITS=64','-I',a.source]
    glibc_equal=['-ffreestanding','-fno-builtin','-fstack-protector-strong','-fPIC','-ftls-model=initial-exec']
    for m in modules:
        run(['bash',a.sdk,'--velc-dynamic',*flags,'-c',a.source/(m+'.c'),'-o',m+'.o'])
        run(['cc',*glibc_equal,*flags,'-c',a.source/(m+'.c'),'-o','glibc-'+m+'.o'])
    c=[m+'.o' for m in modules]
    for n in names[:2]:
        run(['bash',a.sdk,*c,'-o',n]);assert sha(a.core/'libvelc.a')==before_archive
    assert sha(d/names[0])==sha(d/names[1])
    run([a.musl/'bin/musl-gcc','-static','-no-pie',*c,'-o','musl'])
    run(['cc','-static','-no-pie',*('glibc-'+m+'.o' for m in modules),'-o','glibc'])
    run(['cc','-static','-Wall','-Wextra','-Werror','-O2',home/'rss-child.c','-o','rss-child'])
    for n in names:
        assert 'INTERP' not in run(['readelf','-lW',d/n]) and not run(['nm','-u',d/n])
    io={}
    for label,raw in bench_rows().items():
        assert 1024*1024<len(raw)<4*1024*1024
        coded=bz2.compress(raw,compresslevel=9)
        assert bz2.decompress(coded)==raw
        for ext,data in [('raw',raw),('bz2',coded)]:
            pth=d/(label+'.'+ext)
            pth.write_bytes(data)
            io[label,ext]=(pth,len(data),sha(pth))
    emit(seed=seed,rounds=a.rounds,cpu=a.cpu,source_manifest=sha(home/'sources.sha256'),source_pins=pins,
         workload_source=sha(__file__),rss_source=sha(home/'rss-child.c'),rss_elf=sha(d/'rss-child'),
         glibc=run(['getconf','GNU_LIBC_VERSION']).strip(),compiler=run(['cc','-dumpfullversion']).strip(),
         kernel=os.uname().release,load_initial=os.getloadavg(),
         archives={'velc':before_archive,'musl':sha(a.musl/'lib/libc.a'),'glibc':sha(run(['cc','-print-file-name=libc.a']).strip())},
         elf={n:sha(d/n) for n in names},objects={f.name:sha(f) for f in d.glob('*.o')},
         common_objects='velc SDK headers, same input objs for candidate and musl; glibc own headers with SDK equivalent compile flags',
         corpora={label:{ext:{'bytes':io[label,ext][1],'sha256':io[label,ext][2]} for ext in ('raw','bz2')} for label in ('mixed','structured')})
    def trial(n,label,mode,rss):
        src,dst=io[label,'raw' if mode=='compress' else 'bz2'],io[label,'bz2' if mode=='compress' else 'raw']
        output=d/'output'
        args=['taskset','-c',str(a.cpu)]
        if rss:args.append(str(d/'rss-child'))
        args.extend([str(d/n),'-c9' if mode=='compress' else '-dc'])
        with src[0].open('rb') as inf, output.open('wb') as outf:
            before=resource.getrusage(resource.RUSAGE_CHILDREN);t=time.monotonic_ns()
            r=subprocess.run(args,cwd=d,env=env,stdin=inf,stdout=outf,stderr=subprocess.PIPE,timeout=12,check=True)
            wall=time.monotonic_ns()-t;after=resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu=round(((after.ru_utime+after.ru_stime)-(before.ru_utime+before.ru_stime))*1e9)
        assert output.stat().st_size==dst[1] and sha(output)==dst[2],(n,label,mode)
        if rss:
            msg=r.stderr.decode('ascii').rstrip('\n')
            assert msg.startswith('wait4_rss_kib=')
            return int(msg.split('=')[1]),dst[2]
        assert not r.stderr,(n,label,mode)
        return wall,cpu,dst[2]
    cases=[(n,label,mode) for n in names for label in ('structured','mixed') for mode in ('compress','decompress')]
    samples={x:[] for x in cases}
    for r in range(a.rounds):
        order=cases[:];rng.shuffle(order)
        for n,label,mode in order:
            wall,cpu,checked=trial(n,label,mode,False)
            samples[n,label,mode].append((wall,cpu))
            emit(round=r,provider=n,corpus=label,operation=mode,wall_ns=wall,cpu_ns=cpu,verified_output_sha256=checked,
                 raw_mib_s=io[label,'raw'][1]/1048576*1e9/wall)
    for (n,label,mode),v in samples.items():
        for i,k in enumerate(('wall_ns','cpu_ns')):
            x=[z[i] for z in v]
            med=statistics.median(x);q=statistics.quantiles(x,n=4)
            emit(provider=n,corpus=label,operation=mode,metric=k,median=med,mad=statistics.median(abs(y-med) for y in x),q1=q[0],q3=q[2])
    for r in range(3):
        order=cases[:];rng.shuffle(order)
        for n,label,mode in order:
            rss,checked=trial(n,label,mode,True)
            emit(diagnostic='separate_wait4_peak_rss',round=r,provider=n,corpus=label,operation=mode,maxrss_kib=rss,
                 verified_output_sha256=checked)
    emit(load_final=os.getloadavg())
