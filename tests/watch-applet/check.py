#!/usr/bin/env python3
import argparse,json,re,subprocess,sys,tempfile
from pathlib import Path
sys.dont_write_bytecode=True
def show_failure(t,v,tb):
    if isinstance(v,subprocess.CalledProcessError): print(v.stdout,file=sys.stderr)
    sys.__excepthook__(t,v,tb)
sys.excepthook=show_failure
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"apps"))
from busybox_wide import build,digest,COMMIT,cmd

p=argparse.ArgumentParser()
for name in ("core","musl","checkout","profile"):
    p.add_argument("--"+name,type=lambda s:Path(s).resolve(),required=True)
a=p.parse_args()
profile=json.loads(a.profile.read_text())
with tempfile.TemporaryDirectory(prefix="velc-bbwatch-") as td:
    d=Path(td);tree=d/"src";tree.mkdir()
    try:build(a.checkout,tree,a.musl,profile,d/"build.log")
    except Exception:
        print((d/"build.log").read_text()[-6000:],file=sys.stderr);raise
    main="applets/built-in.o"
    files=sorted(x.relative_to(tree).as_posix() for x in tree.rglob("*")
                 if x.is_file() and x.name in ("lib.a","built-in.o") and x.relative_to(tree).as_posix()!=main)
    names=set(re.findall(r'^"([^"]+)" "\\0"$',(tree/"include/applet_tables.h").read_text(),re.M))
    desired={{"test1":"[","test2":"[["}.get(n,n) for n in profile["base"]+profile["extension"]}
    assert len(names)==115 and names==desired and "watch" in names
    source=tree/"procps/watch.c";obj=tree/"procps/watch.o"
    manifest={x:digest(tree/x) for x in (main,*files)}
    worker,transport=d/"worker",d/"transport.o"
    compiler=a.musl/"bin/musl-gcc"
    flags=["-O2","-std=c11","-Wall","-Wextra","-Werror"]
    cmd([compiler,*flags,"-static","-no-pie",HERE/"worker.c","-o",worker])
    cmd(["cc",*flags,"-fno-stack-protector","-c",HERE/"transport.c","-o",transport])
    for name,crt,archive in (("musl",a.musl/"lib/crt1.o",a.musl/"lib/libc.a"),("velc",a.core/"crt1.o",a.core/"libvelc.a")):
        exe=d/name; mp=d/(name+".map")
        cmd(["ld","-static","--gc-sections","--wrap=system","-z","noexecstack","-Map="+str(mp),
             "-o",exe,crt,transport,main,"--start-group",*files,archive,"--end-group"],cwd=tree)
        m=mp.read_text()
        assert [s[5:] for s in m.splitlines() if s.startswith("LOAD ")]==list(map(str,[crt,transport,main,*files,archive]))
        assert "procps/lib.a(watch.o)" in m
        assert not cmd(["nm","-u",exe]).stdout
        assert not re.search(r"\b(?:INTERP|DYNAMIC)\b",cmd(["readelf","-lW",exe]).stdout)
        with worker.open("rb") as f:
            import time
            before=time.monotonic()
            env={"LC_ALL":"C","PATH":"","VELC_WATCH_FIXTURE_FD":str(f.fileno())}
            r=subprocess.run(["watch","-t","-n","1","fixture-command","emit"],executable=exe,
                             cwd=d,env=env,pass_fds=(f.fileno(),),input=b"",capture_output=True,timeout=8)
            elapsed=time.monotonic()-before
            assert (r.returncode,r.stdout,r.stderr)==(0,b"\x1b[H\x1b[Jowned frame\n"*2,b""),(name,r)
            assert elapsed>=0.9,(name,elapsed)
            r=subprocess.run(["watch","-t","-n","1","fixture-command","forbidden"],executable=exe,
                             cwd=d,env=env,pass_fds=(f.fileno(),),input=b"",capture_output=True,timeout=8)
            assert (r.returncode,r.stdout,r.stderr)==(109,b"\x1b[H\x1b[J",b""),(name,r)
        print(json.dumps(dict(provider=name,frames=2,elapsed_seconds=elapsed,unexpected_command_denied=True,
                   runtime_archive=digest(archive),elf=digest(exe))),flush=True)
    assert manifest=={x:digest(tree/x) for x in manifest}
    print(json.dumps(dict(applets=["watch"],rows=2,busybox_commit=COMMIT,
                         source=digest(source),object=digest(obj),profile=digest(a.profile),
                         transport=digest(HERE/"transport.c"),
                         worker=digest(HERE/"worker.c"),scope="original static applet, fixed shell-free system adapter and preopened worker")),flush=True)
