#!/usr/bin/env python3
import subprocess
import sys

def inspect(path, opt):
    rows={}
    for line in subprocess.check_output(["readelf",opt,"-W",path],text=True).splitlines():
        f=line.split()
        if len(f)==8 and f[7] in ("lgammal","lgammal_r","__lgammal_r") and f[6]!="UND":
            assert f[3]=="FUNC" and f[5]=="DEFAULT", f
            rows[f[7]]=(f[1], f[2], f[4], f[6])
    a=rows["__lgammal_r"]
    b=rows["lgammal_r"]
    assert a[2]==rows["lgammal"][2]=="GLOBAL" and b[2]=="WEAK"
    assert a[:2]+a[3:]==b[:2]+b[3:]

inspect(sys.argv[1],"-s")
inspect(sys.argv[2],"--dyn-syms")
inspect(sys.argv[3],"--dyn-syms")
print("PASS lgammal ABI: strong exported __lgammal_r and co-addressed public weak lgammal_r")
