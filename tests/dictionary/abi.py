import re,subprocess,sys
mode,*paths=sys.argv[1:]
pairs=[("__wctype_l","wctype_l"),("__wctrans_l","wctrans_l")]
for path in paths:
    names={}
    for line in subprocess.check_output(["readelf","-W","-s" if path.endswith(".a") else "--dyn-syms",path],text=True).splitlines():
        q=line.split()
        if len(q)==8 and re.fullmatch(r"\d+:",q[0]) and q[6]!="UND":names[q[7]]=q
    if mode=="wctype":
        for name in ("wctype","wctrans","__wctype_l","__wctrans_l"):
            assert names[name][3:6]==["FUNC","GLOBAL","DEFAULT"],(path,name)
        for a,b in pairs:
            x,y=names[a],names[b]
            assert y[3:6]==["FUNC","WEAK","DEFAULT"] and (x[1],x[2],x[6])==(y[1],y[2],y[6]),(path,a,b)
    else:
        for name in ("iconv_open","iconv_close"):
            assert names[name][3:6]==["FUNC","GLOBAL","DEFAULT"],(path,name)
print(f"{mode} declaration names, binding and aliases verified")
