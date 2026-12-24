import re, subprocess, sys
keys={"wcscoll","wcscoll_l","__wcscoll_l","wcsxfrm","wcsxfrm_l","__wcsxfrm_l"}
extra={"wcscasecmp","wcsncasecmp","wcscasecmp_l","wcsncasecmp_l","wcsdup"}
expected={n:("FUNC","WEAK" if n in {"wcscoll_l","wcsxfrm_l"} else "GLOBAL","DEFAULT")
          for n in keys|extra}
def parse(path,names):
    out=subprocess.check_output(["readelf","-Ws",path],text=True)
    values={}
    metadata={}
    for line in out.splitlines():
        a=line.split()
        if len(a)==8 and re.fullmatch(r"\d+:",a[0]) and a[6]!="UND" and a[7] in names:
            values[a[7]]=(a[1],a[6]);metadata[a[7]]=tuple(a[3:6])
    for alias in ("wcscoll_l","wcsxfrm_l"):
        assert values[alias]==values["__"+alias],(path,alias)
    assert metadata=={n:expected[n] for n in names},(path,metadata)
parse(sys.argv[1],keys|extra)
parse(sys.argv[2],keys|extra)
parse(sys.argv[3],keys|extra)
parse(sys.argv[4],keys|extra)
parse(sys.argv[5],keys)
print("11 corresponding pinned full ABI symbols, 6 hosted collation symbols and co-address weak aliases")
