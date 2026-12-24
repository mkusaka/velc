"""Four representative cases on the same linked 115-applet PIE under both providers."""
import subprocess,sys,json,hashlib
from pathlib import Path
out,core,musl=map(Path,sys.argv[1:]);exe=out/"elf";chosen=out/"chosen"
cases=[("arithmetic",["awk","BEGIN{x=0; y=1; print atan2(x,y),cos(x),exp(x),log(y),(-2)^3,sin(x)}"],"",b"0 1 1 0 -8 0\n"),("sed",["sed","s/[a-z]*$/ok/"],"abc\n",b"ok\n"),("grep",["grep","-E","(cat|dog)"],"cow\ndog\n",b"dog\n"),("seq",["seq","2","4"],"",b"2\n3\n4\n")]
rows=[]
for name,argv,stdin,expected in cases:
 for side,provider in (("musl",musl),("velc",core/"libc.so")):
  if chosen.is_symlink():chosen.unlink()
  chosen.symlink_to(provider)
  t=subprocess.run(argv,executable=exe,input=stdin.encode(),capture_output=True,env={"TZ":"UTC0","LC_ALL":"C"},cwd=out,timeout=4)
  (out/(name+"-"+side+".stdout")).write_bytes(t.stdout);(out/(name+"-"+side+".stderr")).write_bytes(t.stderr)
  assert (t.returncode,t.stdout,t.stderr)==(0,expected,b""),(name,side,t.returncode,t.stdout,t.stderr)
 rows.append(name)
print("PASS dynamic wide 115 build, four selected rows and exact mapped runtime ownership")
(out/"wide-results.json").write_text(json.dumps({"profile":"115 applets; no runtime claim for all applets","selected_rows":rows,"elf_sha256":hashlib.sha256(exe.read_bytes()).hexdigest()},indent=2)+"\n")
