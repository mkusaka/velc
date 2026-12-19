import re, subprocess, sys
pairs=[("__nl_langinfo","nl_langinfo"),("__nl_langinfo_l","nl_langinfo_l"),
       ("__strerror_l","strerror_l"),("__newlocale","newlocale"),
       ("__duplocale","duplocale"),("__uselocale","uselocale")]
for path in sys.argv[1:]:
    rows={}
    for line in subprocess.check_output(["readelf","-W","-s" if path.endswith(".a") else "--dyn-syms",path],text=True).splitlines():
        q=line.split()
        if len(q)==8 and re.fullmatch(r"\d+:",q[0]) and q[6]!="UND":
            rows[q[7]]=q
    for a,b in pairs:
        x,y=rows[a],rows[b]
        assert x[3:6]==["FUNC","GLOBAL","DEFAULT"] and y[3:6]==["FUNC","WEAK","DEFAULT"],(path,a,b)
        assert (x[1],x[2],x[6])==(y[1],y[2],y[6]),(path,a,b)
    for n in ["localeconv","strsignal","freelocale"]:
        assert rows[n][3:6]==["FUNC","GLOBAL","DEFAULT"],(path,n)
    x,y=rows["freelocale"],rows["__freelocale"]
    assert y[3:6]==["FUNC","WEAK","DEFAULT"] and (x[1],x[2],x[6])==(y[1],y[2],y[6]),path
print("Locale data strong/weak identities and static/owned metadata verified")
