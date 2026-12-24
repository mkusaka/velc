import re,subprocess,sys
names=set("regcomp regexec regerror regfree".split())
expected={n:("FUNC","GLOBAL","DEFAULT") for n in names}
for path in sys.argv[1:]:
    metadata={}
    for line in subprocess.check_output(["readelf","-Ws",path],text=True).splitlines():
        a=line.split()
        if len(a)==8 and re.fullmatch(r"\d+:",a[0]) and a[6]!="UND" and a[7] in names:
            metadata[a[7]]=tuple(a[3:6])
    assert metadata==expected,(path,metadata)
print("Pinned regcomp regexec regerror regfree ELF binding is GLOBAL DEFAULT FUNC")
