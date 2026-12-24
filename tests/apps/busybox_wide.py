#!/usr/bin/env python3
"""Paired native static link of the exact same BusyBox 115-applet objects.
Only explicit CRT and archives are accepted. Never runs a produced executable.
Missing-symbol results are useful inventories, not passing application tests.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

COMMIT="be7d1b7b1701d225379bc1665487ed0871b592a5"

def digest(p):
    return sha256(p.read_bytes()).hexdigest()

def cmd(argv, *, cwd=None, text=None, output=None, check=True):
    return subprocess.run([str(x) for x in argv],cwd=cwd,input=text,text=True,
                          stdout=output or subprocess.PIPE,stderr=subprocess.STDOUT,
                          env={**os.environ,"LC_ALL":"C"},check=check)

def build(checkout, tree, musl, requested, log):
    for rev in ("HEAD","refs/tags/1_37_0^{commit}"):
        if cmd(["git","rev-parse",rev],cwd=checkout).stdout.strip()!=COMMIT:
            raise ValueError("unexpected BusyBox source revision")
    snap=tree.parent/"source.tar"
    with snap.open("wb") as f: cmd(["git","archive",COMMIT],cwd=checkout,output=f)
    cmd(["tar","xf",snap],cwd=tree)
    make=["make","-s",f"CC={musl}/bin/musl-gcc","HOSTCC=cc"]
    with log.open("w") as f:
        cmd(make+["allnoconfig"],cwd=tree,output=f)
        path=tree/".config"; cfg=path.read_text().splitlines(); enables=requested["base"]+requested["extension"]+requested["features"]+["STATIC","SH_IS_NONE"]
        for key,enabled in [(k.upper(),True) for k in enables]+[("SHELL_ASH",False),("SH_IS_ASH",False)]:
            a,b=f"CONFIG_{key}=y",f"# CONFIG_{key} is not set"
            if cfg.count(a)+cfg.count(b)!=1: raise ValueError("missing or ambiguous switch "+key)
            cfg[cfg.index(a) if a in cfg else cfg.index(b)]=a if enabled else b
        path.write_text("\n".join(cfg)+"\n")
        cmd(make+["oldconfig"],cwd=tree,text="",output=f)
        cmd(make+["-j4","busybox_unstripped"],cwd=tree,output=f)
    return tree

def probe(tree,musl,core,out,requested,expected_count=115):
    header=tree/"include/applet_tables.h"
    names=re.findall(r'^"([^"]+)" "\\0"$',header.read_text(),re.M)
    desired={ {"test1":"[","test2":"[["}.get(n,n) for n in requested["base"]+requested["extension"] }
    if len(names)!=expected_count or set(names)!=desired: raise ValueError(f"unexpected generated applets: {set(names)^desired}")
    files=sorted("./"+x.relative_to(tree).as_posix() for x in tree.rglob("*")
        if x.is_file() and x.name in ("lib.a","built-in.o") and x.relative_to(tree).as_posix()!="applets/built-in.o")
    one="applets/built-in.o"; originals=[one]+files
    manifest="".join(f"{digest(tree/p)}  {p}\n" for p in originals)
    def link(name,crt,archive):
        exe=out/name; mapfile=out/(name+".map")
        cr=[str(crt),one]+files; runs=([str(archive)] if archive else [])
        p=cmd(["ld","-static","--gc-sections","-z","noexecstack","-Map="+str(mapfile),"-o",exe,
               crt,one,"--start-group",*files,*runs,"--end-group"],cwd=tree,check=False)
        (out/(name+".link")).write_text(p.stdout)
        actual=[l[5:] for l in mapfile.read_text().splitlines() if l.startswith("LOAD ")]
        if actual!=cr+runs: raise ValueError(f"{name}: unexpected link input")
        missing=sorted(set(re.findall(r"undefined reference to `([^']+)'",p.stdout)))
        result=dict(status=p.returncode,unresolved=missing,crt_sha256=digest(crt))
        if archive: result["archive_sha256"]=digest(archive)
        if not p.returncode:
            if missing or cmd(["nm","-u",exe]).stdout or re.search(r"\b(?:INTERP|DYNAMIC)\b",cmd(["readelf","-lW",exe]).stdout):
                raise ValueError(f"{name}: unresolved or not truly static")
            result["elf_sha256"]=digest(exe)
        elif not missing or any(not any(z in line for z in ("in function `","undefined reference to `","more undefined references to `")) for line in p.stdout.splitlines()):
            raise ValueError(f"{name}: non-symbol linker error (see log)")
        return result
    reference=link("musl",musl/"lib/crt1.o",musl/"lib/libc.a")
    candidate=link("velc",core/"crt1.o",core/"libvelc.a")
    neg=link("without-runtime",core/"crt1.o",None)
    if reference["status"] or neg["status"]==0 or "__velc_start" not in neg["unresolved"]: raise ValueError("unusable baseline or negative control")
    if manifest!="".join(f"{digest(tree/p)}  {p}\n" for p in originals): raise ValueError("inputs changed between links")
    (out/"inputs.sha256").write_text(manifest)
    config=(tree/".config").read_text().splitlines()
    return dict(schema=1,kind="link-only; no application executed",busybox_commit=COMMIT,
                applets=names,config_values_sha256=sha256(("\n".join(sorted(x for x in config if x.startswith("CONFIG_") or x.startswith("# CONFIG_")))+"\n").encode()).hexdigest(),
                applet_table_sha256=digest(header),app_object_manifest_sha256=sha256(manifest.encode()).hexdigest(),
                reference=reference,candidate=candidate,negative_missing_runtime=True)

def main():
    a=argparse.ArgumentParser();a.add_argument("--musl",type=Path,required=True);a.add_argument("--core",type=Path,required=True)
    a.add_argument("--profile",type=Path,required=True);a.add_argument("--out",type=Path,required=True);a.add_argument("--strict",action="store_true")
    g=a.add_mutually_exclusive_group(required=True);g.add_argument("--checkout",type=Path);g.add_argument("--built-tree",type=Path)
    opt=a.parse_args();out=opt.out.resolve();out.mkdir(parents=True,exist_ok=False)
    requested=json.loads(opt.profile.read_text());musl=opt.musl.resolve();core=opt.core.resolve()
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        if opt.built_tree:
            tree=opt.built_tree.resolve()
        else:
            tree=Path(tmp)/"src";tree.mkdir()
            build(opt.checkout.resolve(),tree,musl,requested,out/"upstream.log")
        report=probe(tree,musl,core,out,requested)
        if opt.built_tree:
            # An arbitrary prebuilt directory is not evidence of its revision.
            if report["app_object_manifest_sha256"] != "fd74c90e1855e40e417eba4275c158b337ff11f25355942d6860b1b267f030e5":
                raise ValueError("unrecognized prebuilt objects; rebuild from --checkout")
            report["source_provenance"]="prior pinned input manifest"
        else:
            report["source_provenance"]="built from pinned git archive"
    (out/"report.json").write_text(json.dumps(report,indent=2)+"\n")
    print(f"BusyBox static 115: {len(report['candidate']['unresolved'])} unresolved, candidate link exit {report['candidate']['status']}; no execution")
    if opt.strict and report["candidate"]["status"]:raise SystemExit(1)
if __name__=="__main__":main()
