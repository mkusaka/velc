"""Linux x86-64 restricted FILE workload; call from a clean temporary directory."""
from pathlib import Path
import csv,hashlib,json,os,platform,random,statistics,subprocess,sys
d=Path.cwd()
if any((d/n).exists() for n in ('buffer.out','input','raw.tsv','report.json')): raise SystemExit('choose an empty output directory')
cpu=sorted(os.sched_getaffinity(0))[0];os.sched_setaffinity(0,{cpu})
n=524288;pattern=bytes((i*13+(i>>7))&255 for i in range(n));h=lambda b:hashlib.sha256(b).hexdigest()
s=h(pattern);expected=sum(pattern);(d/'input').write_bytes(pattern)
names=['before','after','after-control','reference-musl','reference-glibc']
rng=random.Random(431718);rows=[]
for j in range(11):
    for mode in range(4):
        order=names[:];rng.shuffle(order)
        for label in order:
            p=d/('buffer.out' if mode&1 else 'input')
            z=subprocess.run([d/label,str(mode),str(n),p],capture_output=True,check=True,timeout=12)
            checksum,ticks=map(int,z.stdout.split())
            assert checksum==expected and not z.stderr and h(p.read_bytes())==s
            rows.append((j,mode,label,ticks))
with (d/'raw.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t');w.writerow(('round','mode','provider','cpu_ns'));w.writerows(rows)
report={'scope':'one 512KiB regular file, CPU process time, fresh native process per arm, close included, not general libc speed','cpu':cpu,'architecture':platform.machine(),'bytes':n,'content_sha256':s,'object_sha256':h((d/'bench.o').read_bytes()),'elf_sha256':{l:h((d/l).read_bytes()) for l in names},'median_ms':{name:{l:statistics.median(t for _,m,q,t in rows if m==m0 and q==l)/1e6 for l in names} for m0,name in enumerate(('fgetc','fputc','fread4096','fwrite4096'))}}
assert report['elf_sha256']['after']==report['elf_sha256']['after-control'];(d/'report.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['median_ms']))
