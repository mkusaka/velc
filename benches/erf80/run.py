import hashlib,json,os,random,statistics,subprocess
from pathlib import Path
import mpmath as mp
assert mp.__version__=="1.3.0"
mp.mp.dps=100
os.sched_setaffinity(0,{7})
names={'A':'native','A2':'native','musl':'musl','glibc':'glibc'}
bands=('small','transition','tail')
ops=('erfl','erfcl')
def run(n,b,o,p,m):return subprocess.check_output(['./'+n,str(b),str(o),str(p),m],env={'LC_ALL':'C'},timeout=60)
def bits(v):
    m=int.from_bytes(v[:8],'little'); e=int.from_bytes(v[8:10],'little'); n=e&32767
    assert n<32767
    return m,n,e>>15
def actual(v):
    m,e,s=bits(v)
    return (-1 if s else 1)*mp.mpf(m)*mp.power(2,max(e,1)-16446)
def distance(v,w):
    m,e,s=bits(v)
    f=max(-16445,int(mp.floor(mp.log(abs(w),2)))-63) if w else -16445
    return float(abs(actual(v)-w)/mp.power(2,f))
def fnv(x):
    h=14695981039346656037
    for c in x:h=((h^c)*1099511628211)%2**64
    return f'{h:016x}'
expected={};validation=[]
for b,band in enumerate(bands):
    inputs=run('native',b,0,1,'input')
    for o,op in enumerate(ops):
        raw={k:run(v,b,o,1,'raw') for k,v in names.items()}
        assert raw['A']==raw['A2']==raw['musl']
        assert all(len(v)==81920 for v in raw.values())
        for k,v in raw.items():expected[b,o,k]=fnv(v)
        worst={k:0. for k in raw}
        for i in random.Random(91723+b*2+o).sample(range(4096),128):
            x=actual(inputs[i*16:i*16+10]); w=(mp.erf,mp.erfc)[o](x)
            for k,v in raw.items():
                ulps=distance(v[i*20:i*20+10],w)
                worst[k]=max(worst[k],ulps)
                assert ulps<128,(b,o,i,k,ulps)
        validation.append(dict(band=band,op=op,sample=128,max_sample_ulp=worst,
              inputs_sha256=hashlib.sha256(inputs).hexdigest(),output_sha256={k:hashlib.sha256(v).hexdigest() for k,v in raw.items()}))
Path('validation.json').write_text(json.dumps(validation,indent=2)+'\n')
rng=random.Random(585807); rows=[]
with Path('rounds.jsonl').open('w') as f:
    for i in range(17):
        jobs=[(b,o) for b in range(3) for o in range(2)];rng.shuffle(jobs)
        for b,o in jobs:
            order=list(names);rng.shuffle(order); ns={}
            for k in order:
                t,n,h=run(names[k],b,o,32,'timed').decode().split()
                assert int(n)==4096*32 and h==expected[b,o,k]
                ns[k]=int(t)
            row=dict(round=i,band=bands[b],op=ops[o],order=order,ns=ns,calls=4096*32,
                     digest={k:expected[b,o,k] for k in names})
            f.write(json.dumps(row)+'\n'); rows.append(row)
def summarize(xs):
    q1,_,q3=statistics.quantiles(xs,n=4,method='inclusive')
    return [round(x,2) for x in (statistics.median(xs),q1,q3)]
for b in bands:
    for o in ops:
        g=[r for r in rows if (r['band'],r['op'])==(b,o)]
        print(b,o,{k:summarize([r['ns'][k]/r['calls'] for r in g]) for k in names})
        print('paired%', {k:summarize([100*(r['ns']['A']/r['ns'][k]-1) for r in g]) for k in ('A2','musl','glibc')})
