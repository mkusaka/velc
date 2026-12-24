#!/usr/bin/env python3
"""Exercise the downloadable layout without any access to source-private SDK paths."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile

root=Path(__file__).resolve().parents[2]
stage=Path(sys.argv[1]).resolve()
creator=[sys.executable,str(root/"tools/package_sdk.py"),"create"]
def run(argv, cwd=None, env=None):
    return subprocess.check_output(list(map(str,argv)),cwd=cwd,env=env,text=True)
def create(src,out):
    return [*creator,"--stage",src,"--output",out]
def denied(argv, message):
    p=subprocess.run(list(map(str,argv)),capture_output=True,text=True)
    assert p.returncode!=0 and message in p.stderr,(p.returncode,p.stderr)
with tempfile.TemporaryDirectory(prefix="velc sdk real ") as t:
    d=Path(t);a=d/"a.gz";b=d/"b.gz"
    run(create(stage,a));run(create(stage,b));assert a.read_bytes()==b.read_bytes()
    old=hashlib.sha256(a.read_bytes()).hexdigest()
    denied(create(stage,a),"File exists")
    assert hashlib.sha256(a.read_bytes()).hexdigest()==old
    with tarfile.open(a) as f:
        assert all(m.isfile() and Path(m.name).parts[0]=="velc-sdk" and ".." not in Path(m.name).parts for m in f.getmembers())
        f.extractall(d,filter="data")
    sdk=d/"a relocated sdk";(d/"velc-sdk").rename(sdk)
    run(["sha256sum","--quiet","--check","SHA256SUMS"],cwd=sdk)
    poison=d/"ambient";poison.mkdir();(poison/"stdio.h").write_text("#error leaked host search path\n")
    env={"PATH":os.environ["PATH"],"LC_ALL":"C","HOME":str(d),"CPATH":str(poison),"LIBRARY_PATH":str(poison)}
    (d/"sample.c").write_text('#include <stdio.h>\n#include <string.h>\nint main(void){char b[32];if(snprintf(b,sizeof b,"sdk %u",39u)!=6||strcmp(b,"sdk 39"))return 2;return puts(b)<0;}\n')
    cc=sdk/"bin/velc-cc"
    run([cc,"--velc-dynamic","-std=c11","-Werror","-O2","-c","sample.c","-o","sample.o"],d,env)
    for name,opts in [("exec",[]),("pie",["-static-pie"]),("dyn",["--velc-dynamic"])]:
        run([cc,*opts,"sample.o","-o",name],d,env)
        metadata=run(["readelf","-Wlhd",name],d)
        if name=="dyn":
            assert f"Requesting program interpreter: {sdk}/target/velc/libc.so]" in metadata
            assert metadata.count("(NEEDED)")==1 and "Shared library: [libc.so]" in metadata
        else:
            assert "(NEEDED)" not in metadata and "Requesting program interpreter" not in metadata
        assert run([d/name],d,env)=="sdk 39\n"
    moved=d/"second location";sdk.rename(moved)
    assert run([d/"exec"],d,env)==run([d/"pie"],d,env)=="sdk 39\n"
    try: run([d/"dyn"],d,env)
    except FileNotFoundError: pass
    else: raise AssertionError("an application linked to the previous interpreter location was unexpected")
    run([moved/"bin/velc-cc","--velc-dynamic","sample.o","-o","relinked"],d,env)
    assert run([d/"relinked"],d,env)=="sdk 39\n"
    fake=d/"modified";fake.mkdir()
    receipt="sdk-build-inputs.json";meta=json.loads((stage/receipt).read_text())
    for n in [*meta["runtime"],"SHA256SUMS","proof-ledger.json","stdio-verification.json",receipt]:
        shutil.copyfile(stage/n,fake/n)
    # The alternate name is no longer just a string provided by the packager:
    # resetting the receipt to the current source must not relabel a real binary.
    wrong = "default" if meta["profile"] in ("getdelim-musl126","stdio-musl126") else "getdelim-musl126"
    denied([sys.executable,root/"tools/package_sdk.py","record",fake,wrong,meta["reviewed_build_inputs_sha256"]],
           "selected delimiter policy disagrees with compiled proof inventory")
    if meta["profile"] in ("getdelim-musl126", "stdio-musl126"):
        other = "stdio-musl126" if meta["profile"] == "getdelim-musl126" else "getdelim-musl126"
        denied([sys.executable,root/"tools/package_sdk.py","record",fake,other,meta["reviewed_build_inputs_sha256"]],
               "selected stdio aliases disagree with the compiled archive or shared object")
    before=(fake/receipt).read_bytes()
    denied([sys.executable,root/"tools/package_sdk.py","record",fake,meta["profile"],"0"*64],"reviewed inputs changed during build")
    assert (fake/receipt).read_bytes()==before
    meta["reviewed_build_inputs_sha256"]="0"*64
    (fake/receipt).write_text(json.dumps(meta))
    rejected=d/"unexpected.gz"
    denied(create(fake,rejected),"runtime receipt and source/build inputs differ");assert not rejected.exists()
    shutil.copyfile(stage/receipt,fake/receipt)
    with (fake/"libvelc.a").open("ab") as f:f.write(b"x")
    denied(create(fake,rejected),"shipped runtime digest differs: libvelc.a");assert not rejected.exists()
print("PASS local SDK bundle: identical archives, private relocated driver, one C object static/static-PIE/owned interpreter, fresh relink after move, stale receipt, changed archive and overwrite refused")
