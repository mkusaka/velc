import re
import subprocess
import sys
names={"strtold", "strtold_l", "__strtold_l"}
def selected(path):
    text=subprocess.check_output(["readelf","-sW",path],text=True,stderr=subprocess.DEVNULL)
    values={}
    where={}
    for line in text.splitlines():
        parts=line.split()
        if len(parts)==8 and parts[6]!="UND" and parts[7] in names:
            values[parts[7]]=tuple(parts[3:6])
            where[parts[7]]=(parts[1],parts[6])
    assert names==set(values) and where["strtold_l"]==where["__strtold_l"]
    return values
assert selected(sys.argv[1])==selected(sys.argv[2])
text=subprocess.check_output(["objdump","-d","-Mintel",sys.argv[2]],text=True)
entry=re.search(r"<strtold>:\n(.*?)(?=\n\n)",text,re.S)
assert entry and "fld" in entry[1] and "TBYTE PTR" in entry[1]
print("three public binary80 ELF bindings, locale weak alias address, and native ST0 handoff")
