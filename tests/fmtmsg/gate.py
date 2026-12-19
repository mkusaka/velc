#!/usr/bin/env python3
"""No real console is opened; compare exact output bytes and return/errno."""
import argparse,errno,hashlib,itertools,json,os,random,re,stat,struct,subprocess,tempfile
from pathlib import Path
here=Path(__file__).resolve().parent
root=here.parents[1]
p=argparse.ArgumentParser()
for k in ("core","musl","libc_test"):
    p.add_argument("--"+k.replace("_","-"),type=lambda x:Path(x).resolve(),required=True)
a=p.parse_args()
m=a.musl/"bin/musl-gcc"
def sha(f):return hashlib.sha256(f.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory(prefix="velc-fmtmsg-") as tmp:
    d=Path(tmp);fx=here/"fixture.c"
    def run(args):
        return subprocess.check_output(list(map(str,args)),cwd=d,stderr=subprocess.STDOUT,text=True)
    sdk=["cc","-nostdinc","-isystem",root/"abi/musl/include"]
    # Compile the untouched pinned libc-test API source, SDK and musl.
    api=a.libc_test/"src/api/fmtmsg.c"
    assert sha(api)=="9c83562bb57e6a967dc9da56e959da51f06f639c93894d12b6ec664a626a4d7d"
    run([*sdk,"-std=c11","-fsyntax-only","-DX_FMTMSG",api])
    run([m,"-std=c11","-fsyntax-only","-DX_FMTMSG",api])
    run([*sdk,"-x","c++","-std=c++17","-fsyntax-only","-DX_FMTMSG",api])
    static=d/"common-static.o";pic=d/"common-pie.o"
    flags=["-std=c11","-O2","-Wall","-Wextra","-Werror"]
    run([m,*flags,"-DWRAP_CONSOLE","-fPIC","-c",fx,"-o",static])
    run([m,*flags,"-fPIC","-c",fx,"-o",pic])
    run([m,"-static","-no-pie","-Wl,--wrap=open",static,"-o",d/"musl-static"])
    run(["ld","-static","--wrap=open","-z","noexecstack",a.core/"crt1.o",static,a.core/"libvelc.a","-o",d/"velc-static"])
    run([m,*flags,"-DWRAP_CONSOLE","-DTRACK_NATIVE_MODE","-fPIC","-c",fx,"-o",d/"mode.o"])
    run(["ld","-static","--wrap=open","-z","noexecstack",a.core/"crt1.o",d/"mode.o",a.core/"libvelc.a","-o",d/"mode-static"])
    for owner,so in (("musl",a.musl/"lib/libc.so"),("velc",a.core/"libc.so")):
        run([m,"-pie","-Wl,--dynamic-linker,"+str(so),pic,"-o",d/(owner+"-pie")])
        assert "Shared library: [libc.so]" in run(["readelf","-dW",d/(owner+"-pie")])
        assert "[Requesting program interpreter: "+str(so)+"]" in run(["readelf","-lW",d/(owner+"-pie")])
        assert "INTERP" not in run(["readelf","-lW",d/(owner+"-static")])
        assert not run(["nm","-u",d/(owner+"-static")])
        listing=run(["readelf","--dyn-syms","-W",so])
        rows=[l.split() for l in listing.splitlines() if l.split()[-1:]==["fmtmsg"]]
        assert len(rows)==1 and rows[0][3:6]==["FUNC","GLOBAL","DEFAULT"],rows
    # Check the actual call edge before running any static console arm.
    # Native Rust PIC uses an indirect call via a linker-resolved GOT slot;
    # the reference may instead use a direct C call.
    for fixture in ("musl-static","velc-static","mode-static"):
        elf=d/fixture
        segments=[]
        for line in run(["readelf","-lW",elf]).splitlines():
            cols=line.split()
            if cols and cols[0]=="LOAD":
                offset,vm,_,filesz=map(lambda x:int(x,16),cols[1:5])
                segments.append((vm,vm+filesz,offset))
        sym={cols[2]:int(cols[0],16) for line in run(["nm","-n",elf]).splitlines()
             if len(cols:=line.split())==3 and re.fullmatch(r"[0-9a-fA-F]+",cols[0])}
        data=elf.read_bytes()
        targets=set()
        for line in run(["objdump","-d","--disassemble=fmtmsg",elf]).splitlines():
            got=re.search(r"\bcall\s+\*[^#]+#\s+([0-9a-f]+)",line)
            direct=re.search(r"\bcall\s+([0-9a-f]+)\s",line)
            if got:
                slot=int(got[1],16)
                lo,_,offset=next((lo,hi,o) for lo,hi,o in segments if lo<=slot and slot+8<=hi)
                targets.add(struct.unpack_from("<Q",data,offset+slot-lo)[0])
            elif direct:
                targets.add(int(direct[1],16))
        assert sym["__wrap_open"] in targets and sym.get("open") not in targets,fixture
    # /dev/full is the dedicated synthetic Linux ENOSPC test device. Never
    # open /dev/console; wrapper tests use only supplied private descriptors.
    with open("/dev/full","wb",buffering=0) as full:
        inf=os.fstat(full.fileno())
        assert stat.S_ISCHR(inf.st_mode) and (os.major(inf.st_rdev),os.minor(inf.st_rdev))==(1,7)
        def capture(owner,case):
            bits,sev,fields,verb,ps,cs=case
            assert not(owner.endswith("-pie") and bits&512)
            env={"LC_ALL":"C"}
            if verb is not None:env["MSGVERB"]=verb
            with tempfile.TemporaryFile(dir=d) as console:
                console_fd={"ok":console.fileno(),"full":full.fileno(),"missing":None}[cs]
                pass_fds=()
                if bits&512 and console_fd is not None:
                    env["OWN_CONSOLE"]=str(console_fd);pass_fds=(console_fd,)
                stderr=full if ps=="full" else subprocess.PIPE
                r=subprocess.run([d/owner,*map(str,(bits,sev,fields,int(ps=="closed")))],
                    cwd=d,env=env,pass_fds=pass_fds,stdout=subprocess.PIPE,stderr=stderr,timeout=3,check=True)
                console.seek(0)
                return (r.stdout,r.stderr or b"",console.read())
        rng=random.Random(3534)
        words=["label","severity","text","action","tag","","xxx","lab","TAG","textual","タグ"]
        verbs=[None,"","tag","tag:","tag::","tag:text","tag::text",":tag","label:tag:",":","xxx:"+("x"*4096)]
        verbs += [":".join(rng.choice(words) for _ in range(rng.randint(1,8))) for _ in range(100)]
        cases=[(256,sev,fields,v,"ok","ok") for v,sev,fields in
               zip(verbs,itertools.cycle([-2,0,1,2,3,4,17]),itertools.cycle([170,85,0,194,138]))]
        cases += [(256,2,170,"tag",ps,"ok") for ps in ("closed","full")]
        cases += [(0,2,170,"tag","closed","missing")]
        scope={"owned_pie":0,"static":0,"mode":0}
        all_rows=hashlib.sha256()
        for case in cases:
            want=capture("musl-static",case)
            actual=tuple(capture(n,case) for n in ("velc-static","musl-pie","velc-pie"))
            assert all(x==want for x in actual),(case,want,actual)
            if case[4]=="closed" and case[0]==256:assert want[0]==f"1 {errno.EBADF}\n".encode()
            if case[4]=="full":assert want[0]==f"1 {errno.ENOSPC}\n".encode()
            scope["static"]+=1;scope["owned_pie"]+=1
            for x in want:all_rows.update(len(x).to_bytes(8,"little")+x)
        for bits,ps,cs in itertools.product((512,768),("ok","closed","full"),("ok","missing","full")):
            case=(bits,3,170,"tag",ps,cs)
            lo=capture("musl-static",case);hi=capture("velc-static",case)
            assert lo==hi,(case,lo,hi)
            assert capture("mode-static",case)==lo
            expected=-1 if cs!="ok" and bits==768 and ps!="ok" else (
                4 if cs!="ok" else (1 if bits==768 and ps!="ok" else 0))
            assert int(lo[0].split()[0])==expected,(case,lo)
            scope["static"]+=1;scope["mode"]+=1
            for x in lo:all_rows.update(len(x).to_bytes(8,"little")+x)
    print(json.dumps(dict(rows=scope,output_digest=all_rows.hexdigest(),api_sha256=sha(api),objects={f.name:sha(f) for f in (static,pic)},
        scope="exact same C objects per static and PIE; console wrapped static only; kernel /dev/full ENOSPC and closed stderr EBADF; native mode restore checked in separate static arm"),sort_keys=True))
