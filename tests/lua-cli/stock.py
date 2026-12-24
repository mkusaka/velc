"""Original locally pinned Lua assertions; no all.lua or external command tests."""
import hashlib, json, re, subprocess, sys, tempfile
from pathlib import Path
build,lua,ref,own,out=map(Path,sys.argv[1:])
testes=lua/"testes"
lock=Path(__file__).with_name("stock.sha256")
ref=ref.resolve();own=own.resolve()
files=dict((name,sha) for sha,name in (s.split() for s in lock.read_text().splitlines()))
cases=("math","pm","tpack","sort","strings","literals")
assert set(files)=={"testes/"+name+".lua" for name in cases}
for p,h in files.items():
    assert hashlib.sha256((lua/p).read_bytes()).hexdigest()==h
skip={"math":r"random seeds: .*|float random range in .*|integer random range in .*",
      "sort":r"(?:re-)?[Ii]?(?:nvert-)?sorting (?:other )?50000 .* in [0-9.]+ msec\.(?:, with [0-9]+ comparisons)?"}
limits={"strings":436,"literals":298}
results={}
with tempfile.TemporaryDirectory(dir=build) as work:
 for name in cases:
    normalized=[]
    rows={}
    for side in ("musl","velc","musl-pie","velc-pie"):
        exe=build/side
        if side.endswith("-pie"):
            exe=build/"pair"; provider=build/"provider"
            if provider.is_symlink():provider.unlink()
            provider.symlink_to(ref if side=="musl-pie" else own)
        proc=subprocess.run([exe,"-E",testes/(name+".lua")],cwd=work,env={"LC_ALL":"C","TZ":"UTC0"},
                            capture_output=True,timeout=45,check=False)
        stdout=proc.stdout.decode("utf-8",errors="surrogateescape")
        stderr=proc.stderr.decode("utf-8",errors="surrogateescape")
        rows[side]={"exit":proc.returncode,"stdout_sha256":hashlib.sha256(proc.stdout).hexdigest()}
        if name in limits:
            # setlocale accepts any name, but there is no regional data, so
            # both libraries must stop at the same assertion after equal output.
            marker=f":{limits[name]}: assertion failed!"
            if proc.returncode!=1 or marker not in stderr:raise RuntimeError((name,side,proc))
            rows[side]["pinned_limitation"]="named-locale behavioral assertion"
            normalized.append(stdout.splitlines())
            continue
        if proc.returncode or stderr or stdout.splitlines()[-1:]!=["OK"]:
            raise RuntimeError((name,side,proc))
        lines=stdout.splitlines()
        if name in skip:
            kept=[s for s in lines if not re.fullmatch(skip[name],s)]
            if len(lines)-len(kept)!=(3 if name=="math" else 4):raise RuntimeError((name,side,stdout))
            lines=kept
        normalized.append(lines)
    if not all(s==normalized[0] for s in normalized):
        raise RuntimeError((name,normalized))
    results[name]=rows
out.parent.mkdir(parents=True,exist_ok=True)
out.write_text(json.dumps({"source":"Lua v5.4.7 unchanged stock selected suites",
  "normalized_only":"math random statistics; sort timing/comparison count",
  "suite_results":results},indent=2)+"\n")
print("Stock Lua: four-way math/pm/tpack/sort pass; velc strings/literals stop at the same named-locale assertions as pinned musl")
