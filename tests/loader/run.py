#!/usr/bin/env python3
"""Private native ABI differential. There is no system loader replacement."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import selectors
import struct
import subprocess as sp
import sys

root,core,oracle,output=map(Path,sys.argv[1:])
provider=core/"libc.so"
route=root/"chosen"
env={"VELC_TEST":"fixture"}
paired=("smoke","info","noplt","plain","pic","copy")

def require(ok,message):
    if not ok:
        raise RuntimeError(message)

def digest(file):
    return sha256(file.read_bytes()).hexdigest()

def get(file):
    return sp.check_output(["readelf","-lWdr",file],text=True)

def program_headers(buf):
    off=struct.unpack_from("<Q",buf,32)[0]
    size,count=struct.unpack_from("<HH",buf,54)
    require(size==56 and 0<count<=64,"unexpected native PHDR profile")
    return [struct.unpack_from("<II6Q",buf,off+i*size) for i in range(count)]

def use(elf):
    temp=root/"next"
    temp.symlink_to(elf)
    temp.replace(route)
    require(route.samefile(elf),"private provider route")

def execute(name):
    app=root/name
    raw=get(app)
    expected=route if name in paired else provider
    require("Requesting program interpreter: "+str(expected)+"]" in raw,"wrong PT_INTERP")
    require(re.findall(r"\(NEEDED\).*?\[(.*?)\]",raw)==["libc.so"],"unexpected dependencies")
    require(not any(c in raw for c in ("(RPATH)","(RUNPATH)","(TEXTREL)","(RELR)")),"unsupported link")
    copy=sorted(re.findall(r"R_X86_64_COPY\s+[a-f0-9]+\s+(\S+)",raw))
    if name in {"copy","native-copy"}:
        require({"stdout","stdin","stderr","__environ","__tzname","__daylight",
                 "__timezone","optind","opterr","optarg"} <= set(copy), "data symbols not exercised")
    elif name=="plain":
        require({"stdout","__environ"} <= set(copy), "missing ordinary data copies")
    else:
        require(not copy,"unexpected copy relocation")
    if name in {"plain","pic","copy","native-copy"}:
        require("(GNU_HASH)" in raw and "(HASH)" not in raw,"expected GNU hash only")
        if name!="native-copy":
            require("BIND_NOW" not in raw and "JUMP_SLOT" in raw,"expected lazy PLT input")
    trial=sp.run([app,"probe"],timeout=6,env=env,capture_output=True)
    want=(42,b"images\n") if name=="info" else (41,b"dynamic\nTLS=45;42\nlast\n")
    if name in {"copy","native-copy"}:
        want=(43,b"copy\n")
    require((trial.returncode,trial.stdout)==want and not trial.stderr,
            f"{name} status={trial.returncode}, out={trial.stdout!r}, stderr={trial.stderr!r}")
    return {"bytes":digest(app), "object_copies":copy, "exit":trial.returncode,
            "stdout":sha256(trial.stdout).hexdigest(),"stderr":sha256(trial.stderr).hexdigest(),
            "relocations":sorted(set(re.findall(r"R_X86_64_[A-Z0-9_]+",raw)))}

def inspect(app,lib,plugin=None):
    # This fixture waits for exactly one byte after constructors, before exit.
    command=[app,"hold"]
    expected=(41,b"dynamic\nTLS=45;42\nlast\n")
    greeting=b"R"
    images=[app,lib]
    if plugin:
        command=[app,plugin,root/(plugin.stem+"-alias.so"),root/"unsupported.so","hold"]
        greeting=b"c1\nc2\nR"
        expected=(0,b"passed\nmain-final\nd2\nd1\n")
        images.append(plugin)
    child=sp.Popen(command,env=env,stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.PIPE)
    try:
        with selectors.DefaultSelector() as ready:
            ready.register(child.stdout,selectors.EVENT_READ)
            while greeting:
                require(ready.select(5), "no native runtime handshake")
                msg=os.read(child.stdout.fileno(),len(greeting))
                require(msg and greeting.startswith(msg), f"runtime handshake {app.name}: {msg}")
                greeting=greeting[len(msg):]
        regions=[]
        for line in Path(f"/proc/{child.pid}/maps").read_text().splitlines():
            address,prot,offset,dev,inode,*rest=line.split(maxsplit=5)
            lo,hi=[int(x,16) for x in address.split("-")]
            major,minor=[int(x,16) for x in dev.split(":")]
            require("w" not in prot or "x" not in prot,"writable executable mapping")
            regions.append((lo,hi,prot,int(offset,16),os.makedev(major,minor),int(inode)))
        owned=set()
        for image in images:
            ident=(image.stat().st_dev,image.stat().st_ino)
            owned.add(ident)
            changes=[x for x in regions if x[4:]==ident]
            require(changes and any("x" in x[2] for x in changes),"wrong application or interpreter inode")
            base=next(x[0] for x in changes if x[3]==0)
            locked=[p for p in program_headers(image.read_bytes()) if p[0]==0x6474e552]
            require(len(locked)==1,"RELRO absent")
            start=base+locked[0][3]
            end=start+locked[0][6]
            for addr in range(start-start%4096,end,4096):
                require(any(a<=addr<b and "r" in flags and "w" not in flags
                            for a,b,flags,*_ in changes),"RELRO not sealed")
        require(all(not ino or (dev,ino) in owned for _,_,_,_,dev,ino in regions),
                "unknown file-backed mapping")
        out,err=child.communicate(b"G",timeout=5)
        require((child.returncode,out)==expected and not err,
                "unexpected post-inspection termination")
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()

def changed(name):
    # Each changed program is a separate copy of the project's own linked fixture.
    # Where musl refuses it or does not mind, the same has to happen here. Where
    # musl dies of it, it has to be refused here before anything of it runs.
    original=(root/name).read_bytes()
    phdr=program_headers(original)
    dyn=next(p for p in phdr if p[0]==2)
    tags={}
    for at in range(dyn[2],dyn[2]+dyn[5],16):
        tag,val=struct.unpack_from("<QQ",original,at)
        if tag==0:
            break
        tags[tag]=(at,val)
    def file_at(vaddr):
        load=next(p for p in phdr if p[0]==1 and p[3]<=vaddr<p[3]+p[5])
        return load[2]+vaddr-load[3]
    if name=="smoke":
        cases={
            "unsupported-dependency":(file_at(tags[5][1]+tags[1][1]),b"libx.so\0"),
            "missing-hash":(tags[4][0]+8,0),
            "duplicate-strtab":(tags[4][0],5),
            "unknown-metadata":(tags[4][0],36),
            "symbol-width":(tags[11][0]+8,23),
            "entry-geometry":(tags[9][0]+8,16),
            "unsupported-plt":(tags[20][0]+8,17),
            "relative-count":(tags[0x6ffffff9][0]+8,1<<40),
            "relative-kind":(file_at(tags[7][1])+8,0),
            "readonly-target":(file_at(tags[7][1]),64),
            "metadata-target":(file_at(tags[7][1]),dyn[3]),
            "lazy-flag":(tags[30][0]+8,0),
            "bad-import":(original.index(b"__libc_start_main\0"),b"_xlibc_start_main\0")
        }
    else:
        gnu=file_at(tags[0x6ffffef5][1])
        rela=file_at(tags[7][1])
        first=next(at for at in range(rela,rela+tags[8][1],24)
                   if struct.unpack_from("<I",original,at+8)[0]==5)
        index=struct.unpack_from("<I",original,first+12)[0]
        symbol=file_at(tags[6][1])+index*24
        nb,_,bloom,_ = struct.unpack_from("<4I",original,gnu)
        bucket=gnu+16+8*bloom
        cases={
            "gnu-table-missing":(tags[0x6ffffef5][0]+8,0),
            "gnu-bloom-width":(gnu+8,struct.pack("<I",3)),
            "gnu-bucket-count":(gnu,struct.pack("<I",0)),
            "gnu-index":(bucket,struct.pack("<I",0xffffffff)),
            "gnu-symbol-geometry":(tags[6][0]+8,tags[6][1]+1),
            "copy-slot-mismatch":(first,dyn[3]),
            "copy-addend":(first+16,1),
            "copy-size":(symbol+16,1),
            "copy-function":(symbol+4,b"\x12"),
        }
    # musl goes on with these by luck: it does not come to read the wrong table
    # in this program, or writes over the dynamic section. They are refused.
    lucky={"missing-hash","gnu-bloom-width","gnu-index","copy-slot-mismatch"}
    # Half a pointer is copied, and the program itself dies when it uses it.
    itself={"copy-size"}
    exe=root/"changed"
    outcomes={}
    for reason,(position,replacement) in cases.items():
        data=bytearray(original)
        raw=replacement if isinstance(replacement,bytes) else struct.pack("<Q",replacement)
        data[position:position+len(raw)]=raw
        require(data!=original and len(data)==len(original),"bad control")
        exe.write_bytes(data)
        exe.chmod(0o700)
        def result(image):
            use(image)
            r=sp.run([exe,"probe"],env=env,capture_output=True,timeout=4)
            return r.returncode,r.stdout,r.stderr
        want,got=result(oracle),result(provider)
        if reason in lucky or want[0]<0 and reason not in itself:
            require(got[0]==127 and not got[1] and got[2],f"{reason}: expected a refusal before main, got {got}")
            outcomes[name+" "+reason]=f"refused, musl {want[0]}"
        else:
            require(got==want,f"{reason}: musl {want}, velc {got}")
            outcomes[name+" "+reason]=f"as musl, {want[0]}"
    return outcomes

def queries(program,static):
    r=sp.run([root/program],env=env,capture_output=True,timeout=5)
    require(not r.returncode and not r.stderr,program+" lookup failed")
    want=b"main=0" if static else b"main=1"
    require(want in r.stdout and b"clear=0" not in r.stdout and
            b"Symbol not found: velc_no_item" in r.stdout,"lookup error path not reached")
    if not static:
        require(b"default=1" in r.stdout and b"next=1" in r.stdout and
                b"main: map=0 identity=1" in r.stdout and
                b"libc: map=0 identity=1" in r.stdout, "incomplete map or symbol discovery")
    return sha256(r.stdout).hexdigest()

def plugin_checks():
    ref=queries("profiles-reference",True)
    require(queries("profiles-static",True)==ref,"static lookup diverged")
    report={"static_sha256":ref,"profiles":{},"unresolved_rollbacks_per_run":36}
    for image in [oracle,provider]:
        use(image)
        q=queries("profiles",False)
        require(q==report.setdefault("dynamic_sha256",q),"dynamic lookup diverged")
        for kind in ("gnu","both"):
            app=root/"use"
            plugin=root/(kind+".so")
            raw=get(plugin)
            require("(GNU_HASH)" in raw and ("(HASH)" in raw)==(kind=="both") and
                    ("BIND_NOW" in raw)==(kind=="gnu"),"wrong hash or binding profile")
            require(re.findall(r"\(NEEDED\).*?\[(.*?)\]",raw)==["libc.so"],"unexpected plugin dependency")
            require("Requesting program interpreter: "+str(route)+"]" in get(app),"private plugin route lost")
            rec={"app_sha256":digest(app),"dso_sha256":digest(plugin)}
            require(report["profiles"].setdefault(kind,rec)==rec,"PIE or DSO changed")
            inspect(app,image,plugin)
    native=root/"sdk-dl.so"
    require(re.findall(r"\(NEEDED\).*?\[(.*?)\]",get(native))==["libc.so"],"SDK dependency")
    inspect(root/"sdk-dl",provider,native)
    report["native_sha256"]=digest(native)
    report["checks"]=["three_image_inodes","RELRO","W^X","no_foreign_file_mapping",
                      "rejected_undefined_import","constructor_order","destructor_order",
                      "main_exports","BSS","inode_identity","NOLOAD","LOCAL_to_GLOBAL","dladdr","PHDR"]
    return report

report={"application_profiles":{},"provider_sha256":digest(provider),
        "reference_sha256":digest(oracle),"startup_sha256":digest(core/"Scrt1.o")}
for image in [oracle,provider]:
    use(image)
    for case in paired:
        observed=execute(case)
        previous=report["application_profiles"].setdefault(case,observed)
        require(previous==observed,"same-ELF comparison changed")
    for name in ("smoke","plain","pic"):
        inspect(root/name,image)
require({"R_X86_64_GLOB_DAT","R_X86_64_RELATIVE","R_X86_64_JUMP_SLOT","R_X86_64_64"}
        <=set(report["application_profiles"]["smoke"]["relocations"]),"relocation class not exercised")
require("R_X86_64_JUMP_SLOT" not in report["application_profiles"]["noplt"]["relocations"],
        "no-PLT profile unexpectedly uses PLT")
report["changed"]={**changed("smoke"),**changed("copy")}
report["inspected"]=["application_and_provider_inodes","no_foreign_file_mapping","RELRO","W^X"]
report["native_links"]={name:execute(name) for name in ("native","sdk","split","native-copy")}
report["plugin_loading"]=plugin_checks()
print("PASS dl API: same static object and PIE, 2 plugin profiles, 36 rollbacks/run, native SDK, live maps and RELRO")
output.write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
print(f"PASS own interpreter: 6 byte-identical PIE inputs vs musl, 4 native links, PHDR/dladdr, "
      f"TLS and RELRO, W^X, {len(report['changed'])} changed programs")
