#!/usr/bin/env python3
import argparse,json,re,subprocess,sys,tempfile
from pathlib import Path
sys.dont_write_bytecode=True
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"apps"))
from busybox_wide import build,digest,COMMIT,cmd
def main():
 p=argparse.ArgumentParser()
 for key in ("core","musl","checkout","profile"):
  p.add_argument("--"+key,type=lambda s:Path(s).resolve(),required=True)
 p.add_argument("--long-options",action="store_true")
 a=p.parse_args()
 profile=json.loads(a.profile.read_text())
 if a.long_options:profile["features"].append("LONG_OPTS")
 with tempfile.TemporaryDirectory(prefix="velc-bbidentity-") as td:
  d=Path(td);tree=d/"src";tree.mkdir()
  try:build(a.checkout,tree,a.musl,profile,d/"build.log")
  except Exception: print((d/"build.log").read_text()[-6000:],file=sys.stderr);raise
  main="applets/built-in.o"
  files=sorted(x.relative_to(tree).as_posix() for x in tree.rglob("*") if x.is_file() and x.name in ("lib.a","built-in.o") and x.relative_to(tree).as_posix()!=main)
  names=re.findall(r'^"([^"]+)" "\\0"$',(tree/"include/applet_tables.h").read_text(),re.M)
  assert len(names)==115 and {"nproc"}<=set(names)
  manifest={x:digest(tree/x) for x in (main,*files)}
  obj=d/"fixture.o"
  cmd(["cc","-O2","-fno-stack-protector","-Werror","-Wall","-Wextra","-c",Path(__file__).with_name("fixture.c"),"-o",obj])
  wraps=["sched_getaffinity","opendir"]
  fixtures={"cpu0","cpu2","cpu8","cpu10","cpu99","cpufreq","cpuidle","devices"}
  cases=[(("nproc",),b"9\n"),(("nproc","--ignore=1"),b"8\n"),
         (("nproc","--ignore","7"),b"2\n"),(("nproc","--ignore=9"),b"1\n"),
         (("nproc","--ignore=99"),b"1\n"),(("nproc","--all"),b"5\n"),
         (("nproc","--all","--ignore=2"),b"3\n"),(("nproc","--all","--ignore=9"),b"1\n")]
  assert ("CONFIG_LONG_OPTS=y" in (tree/".config").read_text().splitlines())==a.long_options
  if not a.long_options: cases=[(args,b"9\n") for args,_ in cases]
  for owner,crt,archive in (("musl",a.musl/"lib/crt1.o",a.musl/"lib/libc.a"),("velc",a.core/"crt1.o",a.core/"libvelc.a")):
   exe=d/owner; mp=d/(owner+".map")
   cmd(["ld","-static","--gc-sections","-z","noexecstack","-Map="+str(mp),*("--wrap="+x for x in wraps),"-o",exe,crt,obj,main,"--start-group",*files,archive,"--end-group"],cwd=tree)
   m=mp.read_text()
   assert [s[5:] for s in m.splitlines() if s.startswith("LOAD ")]==list(map(str,[crt,obj,main,*files,archive]))
   assert not cmd(["nm","-u",exe]).stdout and not re.search(r"\b(?:INTERP|DYNAMIC)\b",cmd(["readelf","-lW",exe]).stdout)
   definitions=cmd(["nm","-A","--defined-only",archive]).stdout
   for sym in ("fdopendir","readdir"):
    found=re.findall(r"^"+re.escape(str(archive))+r":([^:\n]+):[0-9a-fA-F]+ [TW] "+sym+r"$",definitions,re.M)
    assert len(found)==1 and f"{archive}({found[0]})" in m,(owner,sym,found)
   for args,expected in cases:
    with tempfile.TemporaryDirectory(dir=d) as tmp:
     cwd=Path(tmp)
     cpu=cwd/"cpu.fixture";cpu.mkdir()
     for f in fixtures:(cpu/f).touch()
     r=subprocess.run(args,executable=exe,cwd=cwd,env={"LC_ALL":"C","PATH":""},input=b"",capture_output=True,timeout=5)
     assert (r.returncode,r.stdout,r.stderr)==(0,expected,b""),(owner,args,r.returncode,r.stdout,r.stderr)
     assert {x.name for x in cpu.iterdir()}==fixtures and all(x.stat().st_size==0 for x in cpu.iterdir())
  assert manifest=={x:digest(tree/x) for x in manifest}
  print(json.dumps(dict(applets=["nproc"],rows=len(cases),busybox_commit=COMMIT,input_manifest=manifest,scope="synthetic topology only: wrapped static",long_options=a.long_options)),flush=True)
if __name__=="__main__":main()
