#!/usr/bin/env python3
import argparse,json,re,subprocess,sys,tempfile
from pathlib import Path
sys.dont_write_bytecode=True
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"apps"))
from busybox_wide import build,digest,COMMIT,cmd

p=argparse.ArgumentParser()
for name in ("core","musl","checkout","profile"):
    p.add_argument("--"+name,type=lambda s:Path(s).resolve(),required=True)
a=p.parse_args()
profile=json.loads(a.profile.read_text())
with tempfile.TemporaryDirectory(prefix="velc-bbtimeout-") as td:
    d=Path(td);tree=d/"src";tree.mkdir()
    try:build(a.checkout,tree,a.musl,profile,d/"build.log")
    except Exception:
        print((d/"build.log").read_text()[-6000:],file=sys.stderr);raise
    main="applets/built-in.o"
    files=sorted(x.relative_to(tree).as_posix() for x in tree.rglob("*")
                 if x.is_file() and x.name in ("lib.a","built-in.o") and x.relative_to(tree).as_posix()!=main)
    names=set(re.findall(r'^"([^"]+)" "\\0"$',(tree/"include/applet_tables.h").read_text(),re.M))
    desired={{"test1":"[","test2":"[["}.get(n,n) for n in profile["base"]+profile["extension"]}
    assert len(names)==115 and names==desired and "timeout" in names
    source=tree/"coreutils/timeout.c";obj=tree/"coreutils/timeout.o"
    manifest={x:digest(tree/x) for x in (main,*files)}
    launcher,worker,transport=[d/f for f in ("launch","worker","transport.o")]
    compiler=a.musl/"bin/musl-gcc"
    flags=["-O2","-std=c11","-Wall","-Wextra","-Werror"]
    for source_name,binary in (("launcher.c",launcher),("worker.c",worker)):
        cmd(["cc" if source_name == "launcher.c" else compiler,*flags,"-static","-no-pie",HERE/source_name,"-o",binary])
    cmd([compiler,*flags,"-fno-stack-protector","-c",HERE/"transport.c","-o",transport])
    for name,crt,archive in (("musl",a.musl/"lib/crt1.o",a.musl/"lib/libc.a"),("velc",a.core/"crt1.o",a.core/"libvelc.a")):
        exe=d/name; mp=d/(name+".map")
        cmd(["ld","-static","--gc-sections","--wrap=kill","-z","noexecstack","-Map="+str(mp),
             "-o",exe,crt,transport,main,"--start-group",*files,archive,"--end-group"],cwd=tree)
        m=mp.read_text()
        assert [s[5:] for s in m.splitlines() if s.startswith("LOAD ")]==list(map(str,[crt,transport,main,*files,archive]))
        assert "coreutils/lib.a(timeout.o)" in m
        assert not cmd(["nm","-u",exe]).stdout
        assert not re.search(r"\b(?:INTERP|DYNAMIC)\b",cmd(["readelf","-lW",exe]).stdout)
        for mode,rc,out in (("fast",7,b"fast\n"),("slow",79,b"slow-ready\n")):
            r=subprocess.run([launcher,exe,worker,mode],cwd=d,env={"LC_ALL":"C","PATH":""},
                             input=b"",capture_output=True,timeout=12)
            assert (r.returncode,r.stdout,r.stderr)==(rc,out,b""),(name,mode,r)
            print(json.dumps(dict(provider=name,case=mode,code=rc,stdout=out.decode().strip(),
                       runtime_archive=digest(archive),elf=digest(exe))),flush=True)
    assert manifest=={x:digest(tree/x) for x in manifest}
    print(json.dumps(dict(applets=["timeout"],rows=2,busybox_commit=COMMIT,
                         source=digest(source),object=digest(obj),profile=digest(a.profile),
                         transport=digest(HERE/"transport.c"),supervisor=digest(HERE/"launcher.c"),
                         worker=digest(HERE/"worker.c"),scope="original static applet, fixture-only pidfd signal adapter")),flush=True)
