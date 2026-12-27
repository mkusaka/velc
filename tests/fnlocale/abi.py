import re,subprocess,sys
from pathlib import Path
def entries(path, dynamic):
    rows={}
    for line in subprocess.check_output(["readelf","-W","--dyn-syms" if dynamic else "-s",path],text=True).splitlines():
        m=re.match(r"\s*\d+:\s+\S+\s+\d+\s+(\w+)\s+(\w+)\s+(\w+)\s+(\S+)\s+(\S+)",line)
        if m and m[4]!="UND": rows.setdefault(m[5],[]).append(tuple(m.groups()[:3]))
    return rows
archive,native,hosted=map(Path,sys.argv[1:])
for path in (archive,native,hosted):
    rows=entries(path,path!=archive)
    assert rows["fnmatch"]==[("FUNC","GLOBAL","DEFAULT")],(path,rows.get("fnmatch"))
    if path==archive:
        assert rows["__velc_ascii_fnmatch"]==[("FUNC","GLOBAL","HIDDEN")]
    else:
        assert "__velc_ascii_fnmatch" not in rows
        assert "(NEEDED)" not in subprocess.check_output(["readelf","-dW",path],text=True)
members=subprocess.check_output(["nm","-A","-g","--defined-only",archive],text=True)
assert re.search(r"(?m)^.*:wctype-fnmatch\.o:[0-9a-f]+ T fnmatch$",members)
print("single native wctype fnmatch owner; hosted-only checked ASCII entry; no dependencies")
