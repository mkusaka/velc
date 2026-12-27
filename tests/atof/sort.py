#!/usr/bin/env python3
"""Genuine pinned BusyBox full-sort atof consumer, original object ownership."""
import argparse
import importlib.util
from pathlib import Path
import re
import subprocess
import tempfile
import json
p=argparse.ArgumentParser()
p.add_argument("--repo",type=Path,required=True)
p.add_argument("--checkout",type=Path,required=True)
p.add_argument("--musl",type=Path,required=True)
p.add_argument("--core",type=Path,required=True)
p.add_argument("--out",type=Path,required=True)
a=p.parse_args()
spec=importlib.util.spec_from_file_location("busybox_wide",a.repo/"tests/apps/busybox_wide.py")
bb=importlib.util.module_from_spec(spec)
spec.loader.exec_module(bb)
cfg=dict(base=["sort"],extension=[],features=["FEATURE_SORT_BIG"])
out=a.out.resolve()
out.mkdir(parents=True,exist_ok=False)
with tempfile.TemporaryDirectory(dir=out) as d:
    src=Path(d)/"src"
    src.mkdir()
    bb.build(a.checkout.resolve(),src,a.musl.resolve(),cfg,out/"upstream.log")
    if not re.search(r"^\s*U atof$",bb.cmd(["nm","-u",src/"coreutils/sort.o"]).stdout,re.M):
        raise ValueError("original sort.o does not really use atof")
    meta=bb.probe(src,a.musl.resolve(),a.core.resolve(),out,cfg,expected_count=1)
    if meta["candidate"]["status"]:
        raise ValueError(f"original sort native link fails: {meta['candidate']}")
    owner=re.search(r"(?m)^LOAD .*libvelc.a$", (out/"velc.map").read_text())
    if not owner or not re.search(r"(?m)^.*libvelc\.a\(strtod-atof\.o\)\n\s+.*\(atof\)$",(out/"velc.map").read_text()):
        raise ValueError("atof was not pulled from native parser member")
    cases=[
        ("decimal-exponent", ["-n"], ("-2.125 lower","-0.125 negative","-1.25e-3 middle","0 almost",
                                      "1e-8 tiny-positive","0.03125 small","2.0 two","9e2 largest")),
        ("reverse",["-nr"],("9e2 largest","2.0 two","0.03125 small","1e-8 tiny-positive",
                                       "0 almost","-1.25e-3 middle","-0.125 negative","-2.125 lower")),
        ("field",["-k","2,2n"],("b -0.125","x -1.25e-3","e 1e-8","d 0.03125","q 2.0")),
    ]
    for name,flags,rows in cases:
        fixture=("\n".join(rows[2:]+rows[:2])+"\n").encode()
        expected=("\n".join(rows)+"\n").encode()
        for elf in ("musl","velc"):
            exe=src/"sort"
            if exe.is_symlink():exe.unlink()
            exe.symlink_to(out/elf)
            q=subprocess.run([exe,*flags],input=fixture,capture_output=True,cwd=src,
                             env={"LC_ALL":"C","TZ":"UTC0"},timeout=10,check=False)
            if (q.returncode,q.stdout,q.stderr)!=(0,expected,b""):
                raise ValueError(f"{elf} {name}: {q!r} != {expected!r}")
    meta["kind"]="paired original static link and native numerical sort behavior"
    meta["runtime_fixtures"]=[name for name,_,_ in cases]
    (out/"report.json").write_text(json.dumps(meta,indent=2)+"\n")
print("Original BusyBox full sort: atof owned by velc strtod-atof.o, 3 semantic fixtures")
