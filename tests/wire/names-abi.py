import re,subprocess,sys
from pathlib import Path
public={
    "dn_skipname":("FUNC","GLOBAL","DEFAULT"),
    "ns_name_uncompress":("FUNC","GLOBAL","DEFAULT"),
    "dn_expand":("FUNC","WEAK","DEFAULT"),
}
def rows(path,dyn=False):
    args=["readelf","--dyn-syms" if dyn else "-s","-W",path]
    result={}
    for line in subprocess.check_output(args,text=True).splitlines():
        parts=line.split()
        if len(parts)==8 and re.fullmatch(r"\d+:",parts[0]) and parts[6]!="UND" and parts[7] in set(public)|{"__dn_expand"}:
            result[parts[7]]=parts[3:6],parts[1],parts[6],parts[2]
    return result
for path in sys.argv[1:]:
    is_archive=Path(path).suffix==".a"
    entries=rows(path,not is_archive)
    for n,want in public.items():
        assert tuple(entries[n][0])==want,(path,n,entries)
    if is_archive:
        a,b=entries["__dn_expand"],entries["dn_expand"]
        assert tuple(a[0])==("FUNC","GLOBAL","HIDDEN") and a[1:]==b[1:],(path,a,b)
    else:
        assert "__dn_expand" not in entries,(path,entries)
print("Pinned name-field ABI: two strong public names and one weak alias of a hidden strong body")
