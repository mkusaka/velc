#!/usr/bin/env python3
"""Unmodified pinned single-applet BusyBox grep notes, exact private fixtures."""
import argparse, importlib.util, json, subprocess, tempfile
from pathlib import Path
arg=argparse.ArgumentParser()
for n in ("repo","checkout","musl","core","out"): arg.add_argument("--"+n,required=True,type=Path)
a=arg.parse_args()
spec=importlib.util.spec_from_file_location("busybox_wide",a.repo/"tests/apps/busybox_wide.py")
bb=importlib.util.module_from_spec(spec)
spec.loader.exec_module(bb)
cfg=dict(base=["grep"],extension=[],features=["LOCALE_SUPPORT"])
out=a.out.resolve()
out.mkdir(parents=True,exist_ok=False)
fixtures=[
("character",["-E","^.$"],"猫\néé\nÉ\nβ猫\na\n🦊\n","猫\nÉ\na\n🦊\n"),
("unicode-fold",["-Ei","^(é+|猫)$"],"猫\néÉ\nxo\nÉ\n","猫\néÉ\nÉ\n"),
("letters",["-E","^[[:alpha:]]+$"],"猫\n𐐀\n٢\n9\nβ猫\n🦊\n","猫\n𐐀\n٢\nβ猫\n"),
("range",["-E","^[α-ω]+$"],"猫\nβ\nδω\nΩ\nx\n","β\nδω\n"),
]
with tempfile.TemporaryDirectory(dir=out) as temp:
    src=Path(temp)/"src";src.mkdir()
    bb.build(a.checkout.resolve(),src,a.musl.resolve(),cfg,out/"upstream.log")
    if " U regexec" not in bb.cmd(["nm","-u",src/"findutils/grep.o"]).stdout:
        raise ValueError("original grep.o does not import regexec")
    meta=bb.probe(src,a.musl.resolve(),a.core.resolve(),out,cfg,expected_count=1)
    if meta["candidate"]["status"] or "libvelc.a(regex.o)" not in (out/"velc.map").read_text():
        raise ValueError(f"unexpected native linkage: {meta['candidate']}")
    for side in ("musl","velc"):
        exe=src/"grep"
        if exe.is_symlink(): exe.unlink()
        exe.symlink_to(out/side)
        for name,flags,data,expect in fixtures:
            t=subprocess.run([exe,*flags],input=data.encode(),capture_output=True,cwd=src,
                             env={"LC_ALL":"C.UTF-8","TZ":"UTC0"},timeout=10)
            if (t.returncode,t.stdout,t.stderr)!=(0,expect.encode(),b""):
                raise ValueError(f"{side} {name}: {t}")
meta["runtime_fixtures"]=[n for n,_,_,_ in fixtures]
meta["kind"]="paired original static link and native UTF-8 grep fixtures"
(out/"report.json").write_text(json.dumps(meta,indent=2)+"\n")
print("Original BusyBox grep: 4 synthetic UTF-8 checks exact")
