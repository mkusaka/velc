#!/usr/bin/env python3
"""Offline same-C-object single-word wcsstr benchmark; private ELF builds."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import statistics
import subprocess as sp
import sys
import tempfile

CASES = [
    ("short-early",15,300000,3), ("long-early",32768,8192,1),
    ("long-absent",32768,1024,None), ("multi-late",512,10000,400),
    ("multi-absent",512,10000,None),
]
LABELS = ("old-A","old-B","fast","split","musl","glibc")


def run(args, **kwargs):
    return sp.check_output(args, stderr=sp.PIPE, text=True, **kwargs).strip()


def sha(path):
    with Path(path).open("rb") as fh:
        return hashlib.file_digest(fh,"sha256").hexdigest()


def load():
    return os.getloadavg()[0]


def summarize(values):
    q = statistics.quantiles(values, n=4, method="inclusive")
    m = statistics.median(values)
    return {"median":m,"mad":statistics.median(abs(x-m) for x in values),"q1":q[0],"q3":q[2]}


def main():
    p=argparse.ArgumentParser()
    for key in ("old","fast","split","musl"):p.add_argument("--"+key,type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--cpu",type=int,default=7)
    p.add_argument("--rounds",type=int,default=15)
    p.add_argument("--seed",type=int,default=481051)
    args=p.parse_args()
    if args.rounds<11: p.error("at least 11 rounds")
    pth=Path(__file__).resolve().parent
    for name in ("old","fast","split","musl"):
        setattr(args,name,getattr(args,name).resolve(strict=True))
    os.sched_setaffinity(0,{args.cpu})
    env={"LC_ALL":"C"}
    with tempfile.TemporaryDirectory(prefix="velc-widebench-") as scratch, args.output.open("x") as out:
        tmp=Path(scratch)
        common=tmp/"main.o"
        run([args.musl/"bin/musl-gcc","-std=c11","-O2","-fno-builtin","-fPIE",
             "-Wall","-Wextra","-Werror","-c",pth/"main.c","-o",common])
        providers={k:(getattr(args,k)/"crt1.o",getattr(args,k)/"libvelc.a") for k in ("old","fast","split")}
        providers["musl"]=(args.musl/"lib/crt1.o",args.musl/"lib/libc.a")
        binaries={}
        for label in LABELS:
            exe=tmp/label
            binaries[label]=exe
            if label=="glibc":
                run(["cc","-static","-no-pie","-Wl,-z,noexecstack",common,"-o",exe])
            else:
                crt, library=providers["old" if label in ("old-A","old-B") else label]
                mp=tmp/(label+".map")
                run(["ld","-static","-z","noexecstack","-Map",mp,crt,common,library,"-o",exe])
                assert [line[5:] for line in mp.read_text().splitlines() if line.startswith("LOAD ")]==[str(crt),str(common),str(library)]
            assert not run(["nm","-u",exe])
            assert "INTERP" not in run(["readelf","-lW",exe])
        glibc=run(["cc","-print-file-name=libc.a"])
        assert sha(binaries["old-A"])==sha(binaries["old-B"])
        def emit(x):
            out.write(json.dumps(x,sort_keys=True)+"\n");out.flush()
        emit({"kind":"metadata","cpu":args.cpu,"rounds":args.rounds,"seed":args.seed,"load1_start":load(),
              "common_obj_sha256":sha(common),"fixture_sha256":sha(pth/"main.c"),
              "glibc":run(["getconf","GNU_LIBC_VERSION"]),"glibc_archive_sha256":sha(glibc),
              "archive_sha256":{name:sha(v[1]) for name,v in providers.items()},
              "exe_sha256":{name:sha(v) for name,v in binaries.items()}})
        def one(label,index):
            name,length,count,where=CASES[index]
            got=run([binaries[label],str(index)],env=env,timeout=4)
            loops,wall,cpu,acc,touch=map(int,got.split())
            # Every timed call checked its returned pointer in C.
            # Pre-touch sums independently derived from the synthetic inputs.
            expected_touch=sum(0 if j==length else 97 for j in range(0,length+1,256))
            assert loops==count and acc==((where+1)*count if where is not None else 0) and touch==expected_touch and wall>0 and cpu>0
            return dict(case=name,arm=label,wall_ns=wall,cpu_ns=cpu,loops=loops,pointer_digest=acc,pre_touch=touch)
        for label in LABELS:
            for index in range(len(CASES)):one(label,index)
        rnd=random.Random(args.seed); rows=[]
        universe=[(label,i) for label in LABELS for i in range(len(CASES))]
        for roundno in range(args.rounds):
            pairs=universe[:];rnd.shuffle(pairs)
            for order,(label,index) in enumerate(pairs):
                d=dict(kind="run",round=roundno,order=order,**one(label,index))
                rows.append(d);emit(d)
        for name,*_ in CASES:
            current=[x for x in rows if x["case"]==name]
            samples={(x["round"],x["arm"]):x["cpu_ns"]/x["loops"] for x in current}
            payload={l:{"cpu_ns_call":summarize([x["cpu_ns"]/x["loops"] for x in current if x["arm"]==l]),
                        "wall_ns_call":summarize([x["wall_ns"]/x["loops"] for x in current if x["arm"]==l])} for l in LABELS}
            ratios={l:summarize([samples[(r,l)]/samples[(r,"old-A")] for r in range(args.rounds)]) for l in LABELS[1:]}
            emit({"kind":"summary","case":name,"arms":payload,"cpu_ratios_to_old_A":ratios})
        emit({"kind":"finish","load1_end":load(),"runs":len(rows)})

if __name__=="__main__":
    main()
