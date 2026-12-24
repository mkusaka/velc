import re,subprocess,sys
names={"wcstod","wcstof","wcstold"}
def get(path):
    out=subprocess.check_output(["readelf","-Ws",path],text=True)
    r={}
    for row in out.splitlines():
        a=row.split()
        if len(a)<8 or not re.fullmatch(r"\d+:",a[0]) or a[6]=="UND":continue
        name=a[7]
        assert name not in {x+"_l" for x in names},name
        if name in names:
            assert a[3:6]==["FUNC","GLOBAL","DEFAULT"],row
            r[name]=tuple(a[3:6])
    assert set(r)==names,(path,r)
    return r
base=get(sys.argv[1])
for p in sys.argv[2:]:assert get(p)==base
print("Three strong GLOBAL DEFAULT wcsto floating exports; no _l aliases")
