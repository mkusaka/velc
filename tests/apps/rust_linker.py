#!/usr/bin/env python3
"""A strict custom rustc linker for an application test, never a system driver.

Do not forward search paths or -lc to any linker. The rustc fat-LTO product
is held constant and linked twice, with different explicitly named CRT and
libc archives. The only other permitted inputs are pinned Rust compiler
builtins and the target's LLVM unwinder. No self-contained Rust libc.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def text(*argv):
    return subprocess.check_output(argv, text=True)


args=sys.argv[1:]
out=Path.cwd()
core=Path(os.environ["VELC_LINK_CORE"]).resolve()
ref=Path(os.environ["MUSL_PREFIX"]).resolve()/"lib"
sysroot=Path(os.environ["VELC_RUST_LIB"]).resolve()
require(out.parent.name=="rust-std" and out.name in {"hello","workload","process"}, "unsafe working directory")
require(args.count("-o")==1 and Path(args[args.index("-o")+1]).resolve()==out/"velc",
        "unexpected rustc output")
objects=[Path(x).resolve() for x in args if x.endswith(".o")]
require(len(objects)==1 and objects[0].name.endswith(".rcgu.o") and
        out in objects[0].parents, "expected one local fat-LTO application object")
rlibs=[Path(x).resolve() for x in args if x.endswith(".rlib")]
require(len(rlibs)==1 and rlibs[0].parent==sysroot and
        rlibs[0].name.startswith("libcompiler_builtins-"), "unexpected rlib")
require(not [a for a in args if a.endswith((".a",".so")) or a.startswith("@")],
        "unexpected prelinked inputs or response file")
require(set(a for a in args if a.startswith("-l"))=={"-lc","-lunwind"},
        "unexpected default link requirements")
app=out/"application.o"
shutil.copyfile(objects[0],app)
require("std::" in text("nm","-C",app), "expected Rust std in the fat-LTO object")
runtime_support=[rlibs[0],sysroot/"self-contained"/"libunwind.a"]
common=["ld","-static","--gc-sections","-z","noexecstack","-z","relro"]
inputs={"musl":(ref/"crt1.o",ref/"libc.a"),"velc":(core/"crt1.o",core/"libvelc.a")}
for label,(crt,archive) in inputs.items():
    binary=out/label
    ldmap=out/(label+".map")
    order=[crt,app,archive,*runtime_support]
    cmd=[*common,"-Map="+str(ldmap),"-o",binary,crt,app,
         "--start-group",archive,*runtime_support,"--end-group"]
    result=subprocess.run(cmd, capture_output=True,text=True)
    (out/(label+".link")).write_text(result.stderr)
    missing=sorted(set(re.findall(r"undefined reference to .([^'\n]+)'",result.stderr)))
    (out/(label+".unresolved")).write_text("".join(f"{name}\n" for name in missing))
    require(result.returncode==0,
            f"failed direct {label} link: {missing or result.stderr[:400]}")
    trace=ldmap.read_text()
    loaded=[Path(p).resolve() for p in re.findall(r"^LOAD (.+)$",trace,re.M)]
    require(loaded==order, "unapproved ELF linker input")
    require(not text("nm","-u",binary).strip(), "undefined symbols")
    require("EXEC" in text("readelf","-h",binary)
            and not re.search(r"INTERP|DYNAMIC",text("readelf","-lW",binary)),
            "expected native static ET_EXEC")
    require("NEEDED" not in text("readelf","-dW",binary),"dependency present")
    if label=="velc":
        required_members=["runtime-","velc-","velc_alloc-"]
        if out.name=="process":
            required_members.extend(("spawn-","identity-"))
        for member in required_members:
            require(f"{archive}({member}" in trace, "missing release member "+member)
        # The linker reports section input provenance before the symbol
        # lines. Check representative startup, allocation and memory bindings.
        owner=None
        found={}
        for line in trace.splitlines():
            m=re.match(r"^\s*(?:\.[^\s]+\s+)?0x[0-9a-f]+\s+0x[0-9a-f]+\s+(.+)$",line)
            if m:
                owner=m.group(1)
            symbol=re.match(r"^\s*0x[0-9a-f]+\s+(_start|memcpy|malloc|write|__errno_location)$",line)
            if symbol:
                found[symbol.group(1)]=owner
        for name,member in {"_start":str(crt),"memcpy":f"{archive}(velc-memcpy.o)",
                            "malloc":f"{archive}(velc_alloc-malloc.o)","write":f"{archive}(runtime-write.o)",
                            "__errno_location":f"{archive}(runtime-__errno_location.o)"}.items():
            require(found.get(name)==member,f"wrong ELF provider for {name}: {found.get(name)}")
# A missing-runtime failure checks that rustc and the unwinder did not silently
# provide a libc or CRT. This command intentionally does not use any -l flags.
missing=subprocess.run([*common,"-o",out/"no-libc",core/"crt1.o",app,
                        "--start-group",*runtime_support,"--end-group"],
                       capture_output=True,text=True)
require(missing.returncode!=0 and "__velc_start" in missing.stderr and
        "__errno_location" in missing.stderr,"negative link unexpectedly passed")
report={"application_object_sha256":digest(app),
        "compiler_support":{"builtins_sha256":digest(runtime_support[0]),
                            "llvm_unwind_sha256":digest(runtime_support[1])},
        "candidate_archive_sha256":digest(core/"libvelc.a"),
        "candidate_crt_sha256":digest(core/"crt1.o"),
        "elf_sha256":{key:digest(out/key) for key in inputs},
        "missing_runtime_control":True,"unresolved_symbols":[],
        "allowed_link_inputs":["crt1.o","Rust fat-LTO CGU","one explicit libc archive",
                               "Rust compiler_builtins","LLVM libunwind"],
        "candidate_bindings":{"_start":"crt1.o","memcpy":"velc-memcpy.o","malloc":"velc_alloc-malloc.o",
                              "__errno_location":"runtime-__errno_location.o","write":"runtime-write.o"}}
(out/"link.json").write_text(json.dumps(report,indent=2)+"\n")
