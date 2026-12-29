#!/usr/bin/env python3
import pathlib, re, struct, sys
d=pathlib.Path(sys.argv[1])
out=["// Derived from musl v1.2.6 pow_data.c and exp_data.c.",
     "// Copyright (c) 2018, Arm Limited. SPDX-License-Identifier: MIT"]
def floats(name,body):
    vals=re.findall(r"(-?0x[\da-f.]+p[+-]?\d+)(?:\s*\*\s*(-?\d+|N))?",body,re.I)
    out.append(f"pub(super) const {name}: [f64; {len(vals)}] = [")
    for token, scale in vals:
        f=float.fromhex(token)*(128 if scale=="N" else int(scale or "1"))
        b=struct.unpack(">Q",struct.pack(">d",f))[0]
        out.append(f"    f64::from_bits(0x{b:016x}),")
    out.append("];")
p=(d/"pow_data.c").read_text()
e=(d/"exp_data.c").read_text()
p=re.sub(r"/\*.*?\*/|//[^\n]*","",p,flags=re.S)
e=re.sub(r"/\*.*?\*/|//[^\n]*","",e,flags=re.S)
floats("LOG",p.split(".tab = {")[1])
floats("LP",p.split(".poly = {")[1].split("}")[0])
floats("LN",p.split(".poly")[0])
floats("EP",e.split(".poly = {")[1].split("}")[0])
floats("EN",e.split(".shift")[0])
v=re.findall(r"0x[\da-f]+",e.split(".tab = {")[1])
assert len(v)==256
out+=["pub(super) const EXP: [u64; 256] = ["]+["    "+x+"," for x in v]+["];"]
text="\n".join(out)+"\n"
p=pathlib.Path(__file__).resolve().parent/"src/pow/table.rs"
if "--check" in sys.argv: assert p.read_text()==text
else: p.write_text(text)
