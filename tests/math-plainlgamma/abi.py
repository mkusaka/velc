#!/usr/bin/env python3
"""Assert both real C data exports denote the same writable four bytes."""
import subprocess
import sys

def inspect(path, option):
    d = {}
    for line in subprocess.check_output(["readelf", option, "-W", path], text=True).splitlines():
        f = line.split()
        if len(f) == 8 and f[7] in ("__signgam", "signgam") and f[6] != "UND":
            assert f[3:4] == ["OBJECT"] and f[2] == "4" and f[5] == "DEFAULT"
            d[f[7]] = (f[1], f[4], f[6])
    assert set(d) == {"__signgam", "signgam"}, d
    a, c = d["__signgam"], d["signgam"]
    assert a[0] == c[0] and a[2] == c[2] and a[1] == "GLOBAL" and c[1] == "WEAK", d

inspect(sys.argv[1], "-s")
inspect(sys.argv[2], "--dyn-syms")
inspect(sys.argv[3], "--dyn-syms")
