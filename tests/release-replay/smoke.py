#!/usr/bin/env python3
"""Small integrity controls for the two-build reporter; not a native libc build."""
from pathlib import Path
import hashlib
import importlib.util
import io
import json
import tarfile
import tempfile

spec = importlib.util.spec_from_file_location("replay", Path(__file__).resolve().parents[2]/"tools/reproduce_release.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

def fail(f, why):
    try:
        f()
    except (ValueError, OSError) as e:
        assert why in str(e), (why,str(e))
    else:
        raise AssertionError("undetected negative: "+why)

def fake(root):
    for arch in m.ARCHES:
        d=root/"target"/arch;d.mkdir(parents=True)
        for f in ("libvelc.a", "libvelc.so", "libc.so", "crt1.o", "Scrt1.o", "rcrt1.o", "normal.o", "verified.o"):
            (d/f).write_bytes((f+arch).encode())
        for name in ("verification.json","runtime-verification.json"):
            (d/name).write_text(json.dumps({"verification-results":{"success":True,"errors":0,"is-verifying-entire-crate":True,"verified":1},"func-details":{name+"::one":{}}}))
        (d/"SHA256SUMS").write_text("".join(m.digest(p)+"  "+p.name+"\n" for p in sorted(d.iterdir())))

def rehash(root, name):
    d=root/"target"/"velc";p=d/"SHA256SUMS"
    p.write_text("".join((m.digest(d/name)+"  "+name if s.endswith("  "+name) else s)+"\n" for s in p.read_text().splitlines()))

def main():
    with tempfile.TemporaryDirectory() as t:
        d=Path(t);a=d/"a";b=d/"b";fake(a);fake(b)
        first=m.snapshot(a);m.compare(first,m.snapshot(b))
        # Newer trees declare a separate delimiter policy. Build outputs, not
        # labels, must agree, and absence of the entire policy is an error.
        for tree in (a,b):
            witness=tree/"tests/fgetln/profile-pair.py";witness.parent.mkdir(parents=True);witness.write_text("# synthetic")
        fail(lambda:m.snapshot(a),"missing required profile: getdelim-musl126")
        import shutil
        for tree in (a,b):
            shutil.copytree(tree/"target/velc",tree/"target/getdelim-musl126")
        pol=m.snapshot(a);m.compare(pol,m.snapshot(b))
        bad={k:v for k,v in pol.items() if k!="getdelim-musl126"}
        fail(lambda:m.compare(pol,bad),"release profile set mismatch")
        changed=m.snapshot(b)
        changed["getdelim-musl126"]["compiled"]["normal.o"]="incorrect"
        fail(lambda:m.compare(pol,changed),"getdelim-musl126/compiled mismatch")
        for tree in (a,b):
            w=tree/"tests/stdio-alias-policy/full-profile.py";w.parent.mkdir(parents=True);w.write_text("# synthetic")
        fail(lambda:m.snapshot(a),"missing required profile: stdio-musl126")
        for tree in (a,b):
            shutil.copytree(tree/"target/velc",tree/"target/stdio-musl126")
        full=m.snapshot(a);m.compare(full,m.snapshot(b))
        bad=m.snapshot(b)
        bad["stdio-musl126"]["compiled"]["normal.o"]="incorrect"
        fail(lambda:m.compare(full,bad),"stdio-musl126/compiled mismatch")
        for tree in (a,b):
            (tree/"tests/stdio-alias-policy/full-profile.py").unlink()
        for tree in (a,b):
            (tree/"tests/fgetln/profile-pair.py").unlink()
        p=b/"target"/"velc"/"libvelc.a";p.write_bytes(b"wrong")
        fail(lambda:m.snapshot(b),"manifest mismatch");rehash(b,p.name)
        fail(lambda:m.compare(first,m.snapshot(b)),"compiled mismatch")
        p.write_bytes(b"libvelc.avelc");rehash(b,p.name)
        q=b/"target"/"velc"/"verification.json";j=json.loads(q.read_text());j["func-details"]={"a_different_function":{}};q.write_text(json.dumps(j));rehash(b,q.name)
        fail(lambda:m.compare(first,m.snapshot(b)),"proofs mismatch")
        j["verification-results"]["errors"]=1;q.write_text(json.dumps(j));rehash(b,q.name)
        fail(lambda:m.snapshot(b),"incomplete proof")
        archive=d/"fixture.tar";markers=("Makefile","tools/build.sh","verification/components.py","verification/reviewed.json")
        with tarfile.open(archive,"w") as tf:
            for k in markers:
                data=k.encode();mem=tarfile.TarInfo("velc/"+k);mem.mode=0o755 if k.endswith(".sh") else 0o644;mem.size=len(data)
                tf.addfile(mem,io.BytesIO(data))
        root=m.unpack(archive,d/"good")
        assert (root/"tools/build.sh").read_bytes()==b"tools/build.sh" and (root/"tools/build.sh").stat().st_mode & 0o111
        for i,(path,ty,why) in enumerate([("velc/../outside",tarfile.REGTYPE,"unexpected archive path"),("velc/linked",tarfile.SYMTYPE,"bounded regular"),("velc/.git/config",tarfile.REGTYPE,"unexpected archive path")]):
            with tarfile.open(archive,"w") as tf:
                mem=tarfile.TarInfo(path);mem.type=ty;mem.linkname="dummy" if ty==tarfile.SYMTYPE else "";tf.addfile(mem)
            fail(lambda:m.unpack(archive,d/f"neg{i}"),why)
        assert not (d/"outside").exists()
    print("PASS release reporter controls: distinct verifier inventories, byte and manifest mismatch, invalid verdict and archive inputs")
if __name__=="__main__":
    main()
