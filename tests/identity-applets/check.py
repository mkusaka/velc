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
 a=p.parse_args()
 with tempfile.TemporaryDirectory(prefix="velc-bbidentity-") as td:
  d=Path(td);tree=d/"src";tree.mkdir()
  try:build(a.checkout,tree,a.musl,json.loads(a.profile.read_text()),d/"build.log")
  except Exception: print((d/"build.log").read_text()[-6000:],file=sys.stderr);raise
  main="applets/built-in.o"
  files=sorted(x.relative_to(tree).as_posix() for x in tree.rglob("*") if x.is_file() and x.name in ("lib.a","built-in.o") and x.relative_to(tree).as_posix()!=main)
  names=re.findall(r'^"([^"]+)" "\\0"$',(tree/"include/applet_tables.h").read_text(),re.M)
  assert len(names)==115 and {"id","whoami"}<=set(names)
  manifest={x:digest(tree/x) for x in (main,*files)}
  obj=d/"fixture.o"
  cmd(["cc","-O2","-fno-stack-protector","-Werror","-Wall","-Wextra","-c",Path(__file__).with_name("fixture.c"),"-o",obj])
  wraps=["getuid","geteuid","getgid","getegid","getgroups","fopen","socket","__nscd_query"]
  fixtures={"passwd.fixture":b"fixture-real:x:12001:13001:real:/nowhere:/nowhere\nfixture-effective:x:12002:13002:effective:/nowhere:/nowhere\n","group.fixture":b"fixture-primary:x:13001:fixture-real\nfixture-effective-group:x:13002:fixture-effective\nfixture-extra:x:13003:fixture-real,fixture-effective\n","empty.fixture":b""}
  cases=[(("whoami",),b"fixture-effective\n"),(("id","-u"),b"12002\n"),(("id","-ru"),b"12001\n"),(("id","-g"),b"13002\n"),(("id","-rg"),b"13001\n"),(("id","-un"),b"fixture-effective\n"),(("id","-gn"),b"fixture-effective-group\n"),(("id","-u","fixture-real"),b"12001\n"),(("id","-Gn","fixture-real"),b"fixture-primary fixture-extra\n")]
  for owner,crt,archive in (("musl",a.musl/"lib/crt1.o",a.musl/"lib/libc.a"),("velc",a.core/"crt1.o",a.core/"libvelc.a")):
   exe=d/owner; mp=d/(owner+".map")
   cmd(["ld","-static","--gc-sections","-z","noexecstack","-Map="+str(mp),*("--wrap="+x for x in wraps),"-o",exe,crt,obj,main,"--start-group",*files,archive,"--end-group"],cwd=tree)
   m=mp.read_text()
   assert [s[5:] for s in m.splitlines() if s.startswith("LOAD ")]==list(map(str,[crt,obj,main,*files,archive]))
   assert not cmd(["nm","-u",exe]).stdout and not re.search(r"\b(?:INTERP|DYNAMIC)\b",cmd(["readelf","-lW",exe]).stdout)
   definitions=cmd(["nm","-A","--defined-only",archive]).stdout
   for sym in ("getpwuid","getpwnam","getgrgid","getgrouplist"):
    found=re.findall(r"^"+re.escape(str(archive))+r":([^:\n]+):[0-9a-fA-F]+ [TW] "+sym+r"$",definitions,re.M)
    assert len(found)==1 and f"{archive}({found[0]})" in m,(owner,sym,found)
   for args,expected in cases:
    with tempfile.TemporaryDirectory(dir=d) as tmp:
     cwd=Path(tmp)
     for f,data in fixtures.items():(cwd/f).write_bytes(data)
     r=subprocess.run(args,executable=exe,cwd=cwd,env={"LC_ALL":"C","PATH":""},input=b"",capture_output=True,timeout=5)
     assert (r.returncode,r.stdout,r.stderr)==(0,expected,b""),(owner,args,r.returncode,r.stdout,r.stderr)
     assert {x.name:x.read_bytes() for x in cwd.iterdir()}==fixtures
  assert manifest=={x:digest(tree/x) for x in manifest}
  print(json.dumps(dict(applets=["id","whoami"],rows=len(cases),busybox_commit=COMMIT,input_manifest=manifest,scope="synthetic-only wrapped static")),flush=True)
if __name__=="__main__":main()
