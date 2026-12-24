#!/usr/bin/env python3
"""Compare actual link and proof inputs for the three explicitly named policies."""
import importlib.util
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[2]
def module(name, path):
    s=importlib.util.spec_from_file_location(name,path); m=importlib.util.module_from_spec(s); s.loader.exec_module(m); return m

pair = module("checked_stdio_pair", root/"tests/fgetln/profile-pair.py")
sdk = module("checked_sdk_images", root/"tools/package_sdk.py")
args = [Path(p).resolve() for p in sys.argv[1:]]
if len(args) != 3 or len(set(args)) != 3:
    raise ValueError("three distinct artifact directories required")
entries = [pair.inspect(p, n, pol) for p,n,pol in zip(args,("default","getdelim-musl126","stdio-musl126"),("posix-unsigned-byte","musl-1.2.6","musl-1.2.6"))]
for i,(p,(receipt,members,attrs)) in enumerate(zip(args,entries)):
    pair.require(receipt == sdk.stamp(p, receipt["profile"]), "recorded stdio selection or input differs")
    pair.require(receipt["stdio_unlocked_aliases"] == ("musl-1.2.6" if i==2 else "native-unlocked"),"wrong extension alias policy")
    pair.require(attrs == entries[0][2], "public ELF metadata differs")
    pair.require(receipt["reviewed_build_inputs_sha256"] == entries[0][0]["reviewed_build_inputs_sha256"], "different source roots")
    for prev, prior, _ in entries[:i]:
        pair.require(members.keys()==prior.keys() and {n for n in members if members[n]!=prior[n]}=={"stdio.o"},"unexpected native member difference")
        pair.require({n for n in receipt["runtime"] if receipt["runtime"][n]!=prev["runtime"][n]}=={"libvelc.a","libc.so"},"unexpected distributed runtime difference")
print("PASS three distinct stdio policies: compiled archive and DSO alias identity, checked delimiter logic and all other archive members equal")
