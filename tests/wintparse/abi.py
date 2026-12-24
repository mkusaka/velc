import sys
from pathlib import Path
import subprocess
import tempfile
from collections import Counter
names=set("wcstol wcstoll wcstoimax wcstoul wcstoull wcstoumax".split())
with tempfile.TemporaryDirectory() as tmp:
    p=Path(tmp)/"musl.o"
    p.write_bytes(subprocess.check_output(["ar","p",sys.argv[1],"wcstol.lo"]))
    def read(obj):
        defs=Counter()
        for l in subprocess.check_output(["readelf","-sW",obj],text=True).splitlines():
            cols=l.split()
            if len(cols)==8 and cols[6]!="UND" and cols[4] in ("GLOBAL","WEAK"):
                defs[cols[-1],cols[3],cols[4],cols[5]]+=1
        return defs
    wanted=Counter((n,"FUNC","GLOBAL","DEFAULT") for n in names)
    assert read(sys.argv[2])==read(str(p))==wanted, (read(sys.argv[2]),read(str(p)))
print("all six global default FUNC definitions, no weak or private exports")
