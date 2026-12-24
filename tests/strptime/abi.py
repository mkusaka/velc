import subprocess
import sys
def read(p):
    output=subprocess.check_output(["readelf","-sW",p],text=True,stderr=subprocess.DEVNULL)
    return {tuple(row[3:6]) for row in (l.split() for l in output.splitlines())
        if len(row)==8 and row[6]!="UND" and row[-1]=="strptime"}
expected={("FUNC","GLOBAL","DEFAULT")}
assert read(sys.argv[1])==read(sys.argv[2])==expected
print("strptime GLOBAL DEFAULT FUNC ABI matched; no alias")
