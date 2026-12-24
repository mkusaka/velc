#!/usr/bin/env python3
"""Local scalar square-root replay. Interleaves three owned-library backends."""
import argparse,csv,hashlib,json,os
from pathlib import Path
import platform,statistics,subprocess
def run(args,**kwargs):return subprocess.run(list(map(str,args)),check=True,text=True,capture_output=True,**kwargs).stdout.strip()
def digest(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def main():
    a=argparse.ArgumentParser();a.add_argument("--musl",required=True,type=Path);a.add_argument("--object",required=True,type=Path);a.add_argument("--out",required=True,type=Path);a.add_argument("--prior-object",type=Path);a.add_argument("--samples",type=int,default=9);a.add_argument("--cpu",type=int)
    o=a.parse_args();src=Path(__file__).with_name("sqrt_bench.c");musl=o.musl.resolve();obj=o.object.resolve();dest=o.out.resolve();dest.mkdir(parents=True,exist_ok=False)
    if not 3<=o.samples<=99:raise ValueError("3..99 samples")
    cpu=min(os.sched_getaffinity(0)) if o.cpu is None else o.cpu
    if cpu not in os.sched_getaffinity(0):raise ValueError("CPU is not allowed")
    muslcc=musl/"bin/musl-gcc";mso=musl/"lib/libc.so";glibc_m=Path(run(["cc","-print-file-name=libm.so.6"])).resolve(strict=True)
    co=dest/"harness.o";refm=dest/"reference-musl";refg=dest/"reference-glibc";leaf=dest/"candidate.so"
    run([muslcc,"-std=c11","-O3","-fno-builtin","-fno-lto","-fno-stack-protector","-fPIC","-Wall","-Wextra","-Werror","-c",src,"-o",co])
    run(["cc",co,"-ldl","-o",refg]);run([muslcc,co,"-ldl","-o",refm])
    run(["ld","-shared","-Bsymbolic-functions","-z","defs","-z","noexecstack","-o",leaf,obj])
    if "(NEEDED)" in run(["readelf","-dW",leaf]):raise ValueError("unexpected dependency")
    allowed=["taskset","-c",str(cpu)];peers={"glibc":[refg,glibc_m,glibc_m],"musl":[mso,refm,mso,mso],"velc":[mso,refm,leaf,leaf]}
    old=None
    if o.prior_object:
        old=o.prior_object.resolve();prior=dest/"before.so"
        run(["ld","-shared","-Bsymbolic-functions","-z","defs","-z","noexecstack","-o",prior,old])
        if "(NEEDED)" in run(["readelf","-dW",prior]):raise ValueError("unexpected prior dependency")
        peers["prior_velc"]=[mso,refm,prior,prior]
    wrong=subprocess.run(list(map(str,[*allowed,mso,refm,leaf,mso])),capture_output=True)
    if wrong.returncode!=66:raise ValueError("ownership-negative-control")
    samples=[];digests={};n=0
    for rep in range(-1,o.samples):
        for j in range(len(peers)):
            name=list(peers)[(rep+j)%len(peers)]
            lines=run(allowed+peers[name]).splitlines();seen=set()
            for line in lines:
                typ,case,nn,ns,h=line.split(",");k=(typ,case);n=int(nn)
                if k in seen or (k in digests and digests[k]!=h) or n!=4194304 or int(ns)<=0:raise ValueError("invalid sample or output drift")
                seen.add(k);digests[k]=h
                if rep>=0:samples.append(dict(backend=name,repetition=rep,op=typ,case=case,calls=n,elapsed_ns=int(ns),result_digest=h))
            if len(seen)!=4:raise ValueError("missing case")
    with (dest/"samples.csv").open("w") as f:
        w=csv.DictWriter(f,fieldnames=samples[0],lineterminator="\n");w.writeheader();w.writerows(samples)
    summary={}
    for typ,case in digests:
        row={}
        for name in peers:
            times=[r['elapsed_ns']/n for r in samples if (r['op'],r['case'],r['backend'])==(typ,case,name)]
            m=statistics.median(times);row[name]={"median_ns_call":round(m,4),"median_absolute_deviation":round(statistics.median(abs(x-m) for x in times),4)}
        summary[f"{typ}/{case}"]=row
    cpuinfo=Path("/proc/cpuinfo").read_text().split("\n\n")[0].splitlines()
    report=dict(scope="Same ELF application object; measured core object in isolated PIC DSO (not the full runtime or general performance); masked exceptions; positive normals or 1/16 special -0/+inf. Difference includes an indirect call and loop overhead.",cpu=next(x.split(":",1)[1].strip() for x in cpuinfo if x.startswith("model name")),affinity_cpu=cpu,isa=platform.machine(),kernel=platform.release(),glibc_version=run(["getconf","GNU_LIBC_VERSION"]),samples_per_cell=o.samples,calls_per_sample=n,artifact_sha256={"application_object":digest(co),"candidate_object":digest(obj),"candidate_leaf":digest(leaf),"musl_libc":digest(mso),"glibc_libm":digest(glibc_m)},same_output_all_peers=True,wrong_owner_rejected=True,summary=summary)
    if old:
        report["artifact_sha256"]["prior_object"]=digest(old)
        report["artifact_sha256"]["prior_leaf"]=digest(dest/"before.so")
    (dest/"report.json").write_text(json.dumps(report,indent=2)+"\n");print(json.dumps(summary))
if __name__=="__main__":main()
