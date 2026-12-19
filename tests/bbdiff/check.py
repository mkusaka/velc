#!/usr/bin/env python3
"""Native parity of original pinned BusyBox diff/cmp in a controlled C locale."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "apps"))
from busybox_wide import COMMIT, build

def run(args, cwd=None):
    return subprocess.check_output(list(map(str, args)), cwd=cwd, text=True, stderr=subprocess.STDOUT)

def digest(path):
    return sha256(path.read_bytes()).hexdigest()

def rebuild_editors(tree, sdk, musl, d):
    """Replace the two original applet object members with strict SDK builds."""
    output = d / "strict"
    output.mkdir()
    results = {}
    for name in ("diff", "cmp"):
        obj = f"editors/{name}.o"
        recipe = (tree / f"editors/.{name}.o.cmd").read_text().splitlines()[0]
        pre, sep, recipe = recipe.partition(" := ")
        args = shlex.split(recipe)
        if pre != "cmd_" + obj or not sep or args[0] != str(musl / "bin/musl-gcc"):
            raise AssertionError("unexpected original compile recipe")
        if args[-4:] != ["-c", "-o", obj, f"editors/{name}.c"]:
            raise AssertionError("unexpected object/source inputs")
        out = output / f"{name}.o"
        cmd = [x for x in args[:-4] if not x.startswith("-Wp,-MD,")]
        run([*cmd, "-nostdinc", "-I"+str(sdk), "-c", "-o", out, f"editors/{name}.c"], tree)
        results[name] = digest(out)
    run(["ar", "r", tree/"editors/lib.a", output/"diff.o", output/"cmp.o"])
    return results

def check(main, rels, tree, core, musl, d):
    manifest = {a: digest(tree / a) for a in (main, *rels)}
    ref = musl / "lib"
    app = [main, "--start-group", *rels, "--end-group"]
    for exe, crt, lib in (
        ("musl", ref / "crt1.o", ref / "libc.a"),
        ("velc", core / "crt1.o", core / "libvelc.a"),
    ):
        result = d / exe
        link = d / (exe + ".map")
        run(["ld", "-static", "--gc-sections", "-z", "noexecstack", "-Map=" + str(link),
             "-o", result, crt, *app[:-1], lib, app[-1]], tree)
        if run(["nm", "-u", result]) or re.search(r"\b(?:NEEDED|INTERP)\b", run(["readelf","-ldW",result])):
            raise AssertionError("static executable depends on external runtime " + exe)
        inputs = [line[5:] for line in link.read_text().splitlines() if line.startswith("LOAD ")]
        if inputs != [str(crt), main, *rels, str(lib)]:
            raise AssertionError("non-allowlisted static link closure " + repr(inputs))
    pie, loader = d / "owned", d / "loader"
    run(["ld","-pie","--dynamic-linker",loader,"--gc-sections","-z","noexecstack","-Map="+str(d/"owned.map"),
         "-o",pie,ref/"Scrt1.o",*app,"-L",ref,"-l:libc.so"],tree)
    if re.findall(r"NEEDED.*\[(.*)\]", run(["readelf","-dW",pie])) != ["libc.so"]:
        raise AssertionError("unexpected PIE DSO set")
    if [line[5:] for line in (d/"owned.map").read_text().splitlines() if line.startswith("LOAD ")] != [
        str(ref/"Scrt1.o"), main, *rels, str(ref/"libc.so")
    ]:
        raise AssertionError("non-allowlisted PIE link closure")
    if re.search(r"\b(?:NEEDED|INTERP)\b", run(["readelf","-ldW",core/"libc.so"])):
        raise AssertionError("candidate DSO delegates to another runtime")
    elf_before=digest(pie)
    root=d/"fixture";root.mkdir()
    for side in ("left","right"):
        (root/side/"nested").mkdir(parents=True); (root/side/"empty").mkdir()
        (root/side/"shared").write_bytes(b"both\n")
        (root/side/"nested"/"text").write_bytes((side+"\n").encode())
        (root/side/"extra").write_bytes(b"same\n")
    (root/"equal-a").write_bytes(b"a\nb\n")
    (root/"equal-b").write_bytes(b"a\nb\n")
    (root/"different").write_bytes(b"a\nz\n")
    (root/"binary-a").write_bytes(b"a\x00")
    (root/"binary-b").write_bytes(b"b\x00")
    (root/"left"/"only-here").write_bytes(b"owned\n")
    cases=[
        ("dir-equal",("diff","-qr","left","left"),0,b""),
        ("dir-nested",("diff","-qr","left","right"),1,b"left/nested/text"),
        ("dir-report",("diff","-qs","left","right"),1,b"Only in left: only-here"),
        ("text-unified",("diff","-u","-L","before","-L","after","equal-a","different"),1,b"--- before"),
        ("text-identical",("diff","-q","equal-a","equal-b"),0,b""),
        ("binary",("diff","-q","binary-a","binary-b"),1,b"binary-a"),
        ("cmp-identical",("cmp","equal-a","equal-b"),0,b""),
        ("cmp-different",("cmp","equal-a","different"),1,b"differ"),
        ("cmp-prefix",("cmp","-n","2","equal-a","different"),0,b""),
        ("cmp-bytes",("cmp","-l","binary-a","binary-b"),1,b"141"),
        ("cmp-missing",("cmp","equal-a","missing"),2,b""),
    ]
    results={}
    for mode, exe, so in (("musl-static",d/"musl",None),("velc-static",d/"velc",None),
                         ("musl-pie",pie,ref/"libc.so"),("velc-pie",pie,core/"libc.so")):
        if so:
            loader.unlink(missing_ok=True)
            loader.symlink_to(so)
        assert digest(pie)==elf_before
        for name, argv, status, contains in cases:
            # No PATH, shell, ambient locale, network, or external recipe.
            p=subprocess.run(["busybox",*argv],executable=exe,cwd=root,env={"LC_ALL":"C","TZ":"UTC0","PATH":""},
                             input=b"",capture_output=True,timeout=4)
            record=(p.returncode,p.stdout,p.stderr)
            if p.returncode!=status or contains not in p.stdout or (name=="cmp-missing" and not p.stderr):
                raise AssertionError((mode,name,record))
            if mode=="musl-static":
                results[name]=record
            elif results[name]!=record:
                raise AssertionError((mode,name,results[name],record))
    assert digest(pie)==elf_before
    assert manifest == {a:digest(tree/a) for a in manifest}
    return {"source":COMMIT,"profile":["cmp","diff"],"directory_feature":True,
            "input_members":manifest,"sealed_pie_sha256":elf_before,
            "case_count":len(cases),"observations":{name:{"exit":v[0],
            "stdout_sha":sha256(v[1]).hexdigest(),"stderr_sha":sha256(v[2]).hexdigest()} for name,v in results.items()}}

def main():
    p=argparse.ArgumentParser()
    for name in ("core","checkout","musl"):
        p.add_argument("--"+name,type=Path,required=True)
    a=p.parse_args()
    checkout, core, musl = a.checkout.resolve(), a.core.resolve(), a.musl.resolve()
    with tempfile.TemporaryDirectory(prefix="velc-bbdiff-") as tmp:
        d=Path(tmp); tree=d/"src";tree.mkdir()
        profile={"base":["diff","cmp"],"extension":[],
                 "features":["FEATURE_DIFF_DIR","LONG_OPTS","FEATURE_DIFF_LONG_OPTIONS"]}
        build(checkout,tree,musl,profile,d/"build.log")
        names=re.findall(r'^"([^"]+)" "\\0"$',(tree/"include/applet_tables.h").read_text(),re.M)
        if set(names)!={"diff","cmp"} or len(names)!=2:
            raise AssertionError(names)
        config=(tree/".config").read_text().splitlines()
        if "CONFIG_FEATURE_DIFF_DIR=y" not in config or "CONFIG_SH_IS_NONE=y" not in config:
            raise AssertionError("not the intended private-file profile")
        main="applets/built-in.o"
        rels=sorted(p.relative_to(tree).as_posix() for p in tree.rglob("*")
                    if p.is_file() and p.name in ("lib.a","built-in.o")
                    and p.relative_to(tree).as_posix()!=main)
        sdk=Path(__file__).resolve().parents[2]/"abi/musl/include"
        strict=rebuild_editors(tree,sdk,musl,d)
        result=check(main,rels,tree,core,musl,d)
        result["strict_sdk_applet_object_sha256"]=strict
        result["support_objects_header_origin"]="pinned musl (unchanged upstream common libraries)"
        print(json.dumps(result,sort_keys=True))
        print(f"PASS original BusyBox diff/cmp: {result['case_count']} cases × musl/velc static and owned PIE")

if __name__=="__main__":
    main()
