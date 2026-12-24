#!/usr/bin/env python3
"""Offline controls for source-directed mutation provenance; never proxy a compiler."""
import importlib.util,json,tempfile
from pathlib import Path as P
spec=importlib.util.spec_from_file_location("receipts",P(__file__).resolve().parents[2]/"verification/mutation_receipts.py")
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
def reject(fn,part):
    try: fn()
    except (ValueError,KeyError) as e: assert part in str(e),e
    else: raise RuntimeError("invalid control was admitted: "+part)
with tempfile.TemporaryDirectory() as t:
    r=P(t);s=r/"scratch";e=s/"selector"/"entry.rs";e.parent.mkdir(parents=True)
    orig=r/"crates/owner/source.rs";orig.parent.mkdir(parents=True);orig.write_text("canonical")
    changed=e.with_name("source.rs");changed.write_text("changed");e.write_text("mod source;")
    rows={"selector":("owner","selector/entry.rs","selector/source.rs","crates/owner/source.rs")}
    args=["--compile","--output-json","--emit=obj","--crate-name","owner",str(e),"-o",str(s/"selector.o")]
    assert m.binding(r,s,rows,args)[1]["modified_sha256"]==m.digest(changed)
    wrong=args.copy();wrong[5]=str(changed);reject(lambda:m.binding(r,s,rows,wrong),"wrong compiler input")
    changed.write_bytes(orig.read_bytes());reject(lambda:m.binding(r,s,rows,args),"unchanged")
    (s/"selector.o").touch();reject(lambda:m.binding(r,s,rows,args),"stale object")
v={"verification-results":{"success":False,"encountered-error":True,"encountered-vir-error":False,"errors":1,"verified":0}}
assert m.verdict(1,json.dumps(v),False)["errors"]==1
for rc,out in ((0,False),(1,True),(-9,False)):
    reject(lambda:m.verdict(rc,json.dumps(v),out),"not an actual")
v["verification-results"]["encountered-vir-error"]=True
reject(lambda:m.verdict(1,json.dumps(v),False),"not an actual")
print("PASS mutation receipt controls: wrong owner, unchanged source, stale object and non-proof failures rejected")
