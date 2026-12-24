#!/usr/bin/env python3
"""Check archive's real owner and same-address aliases in the interpreter."""
import subprocess
import sys
def read(path, flag):
    out={}
    for line in subprocess.check_output(["readelf", flag, "-W", path], text=True).splitlines():
        fields=line.split()
        if len(fields)!=8 or fields[3]!="FUNC" or fields[6]=="UND":
            continue
        actual=tuple(fields[1:3]+fields[4:7])
        assert fields[7] not in out or out[fields[7]]==actual
        out[fields[7]]=actual
    return out

obj=read(sys.argv[1],"-s")
dso=read(sys.argv[2],"-s")
dyn=read(sys.argv[2],"--dyn-syms")
for name in ("lgamma_r","lgammaf_r"):
    own="__"+name
    assert obj[own][2:4]==("GLOBAL","HIDDEN")
    assert obj[name][2:4]==("WEAK","DEFAULT")
    assert obj[name][:2]+obj[name][4:]==obj[own][:2]+obj[own][4:]
    assert dso[own][2:4]==("LOCAL","DEFAULT")
    assert name in dyn and own not in dyn
    assert dyn[name][2:4]==("WEAK","DEFAULT")
    assert dyn[name][:2]+dyn[name][4:]==dso[own][:2]+dso[own][4:]
print("PASS lgammar ABI: archive hidden strong and interpreter-local bodies; co-address public weak aliases")
