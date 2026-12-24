import re, subprocess, sys
from pathlib import Path
for s in sys.argv[1:]:
    rows={}
    for line in subprocess.check_output(["readelf","-W","-s" if Path(s).suffix==".a" else "--dyn-syms",s],text=True).splitlines():
        q=line.split()
        if len(q)==8 and re.fullmatch(r"\d+:",q[0]) and q[6]!="UND":
            rows[q[7]]=q
    for n,but in (("wcsftime","GLOBAL"),("__wcsftime_l","GLOBAL"),("wcsftime_l","WEAK")):
        assert rows[n][3:6]==["FUNC",but,"DEFAULT"],(s,n,rows[n])
    a,b=rows["wcsftime_l"],rows["__wcsftime_l"]
    assert (a[1],a[2],a[6])==(b[1],b[2],b[6]),s
    for n in ("__velc_current_zone_name","__velc_civil_utc_name"):
        assert n not in rows if Path(s).suffix!=".a" else n not in rows or rows[n][5]=="HIDDEN"
print("wcsftime public strong and _l weak alias/private zone hooks verified")
