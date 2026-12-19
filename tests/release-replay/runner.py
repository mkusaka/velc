#!/usr/bin/env python3
"""End-to-end *synthetic runner* checks. No result from this fixture is libc evidence."""
from pathlib import Path
import hashlib
import os
import json
import subprocess
import sys
import tarfile
import tempfile
from smoke import fake

def archive(d):
    t=d/"example.tar.gz"
    with tarfile.open(t,"w:gz") as f:
        f.add(d/"source",arcname="velc")
    return t,hashlib.sha256(t.read_bytes()).hexdigest()

def main():
    with tempfile.TemporaryDirectory() as s:
        d=Path(s);src=d/"source";src.mkdir()
        for k in ("tools/build.sh","tools/env.sh","verification/components.py","verification/reviewed.json","verification/boundary.py"):
            p=src/k;p.parent.mkdir(parents=True,exist_ok=True);p.write_text("")
        (src/"tools/checkpoint.py").write_text("""from pathlib import Path
import json
p=Path("evidence");p.mkdir(exist_ok=True)
(p/"checkpoint.json").write_text(json.dumps({"source_manifest_sha256":"synthetic_test_only"}))
""")
        (src/"Makefile").write_text("check:\n\tcp -R sample/target-release target\napplications:\n\t@echo toy-only\n")
        # A profile/alternate command from the caller must not change either
        # replay. These values are inert; the make recipes simply check absence.
        with (src/"Makefile").open("a") as f:
            f.write('check: assert-clean-env\nassert-clean-env:\n\t@test -z "$$VELC_OUT$$VELC_ALLOCATOR$$MUSL_CC$$PYTHONOPTIMIZE$$CPPFLAGS"\n')
        os.environ.update(PYTHONOPTIMIZE="1", CPPFLAGS="-DSYNTHETIC_UNUSED", VELC_OUT="/synthetic/poison-output", VELC_ALLOCATOR="direct", MUSL_CC="/synthetic/poison-cc")
        fake(src/"sample");(src/"sample/target").rename(src/"sample/target-release")
        for k in ("refs/musl-prefix/bin/musl-gcc","tools/verus-x86-linux/verus"):
            p=d/k;p.parent.mkdir(parents=True);p.write_text("")
        cmd=[sys.executable,str(Path(__file__).resolve().parents[2]/"tools/reproduce_release.py"),"run","--tools",str(d/"tools"),"--refs",str(d/"refs")]
        t,digest=archive(d)
        subprocess.run(cmd+["--archive",str(t),"--sha256",digest,"--output",str(d/"pass")],check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        report=json.loads((d/"pass/reproduction.json").read_text());assert report["archive_sha256"]==digest and len(report["full_log_sha256"])==2
        assert all((d/"pass"/n/"full.log").is_file() for n in ("first","second"))
        (src/"Makefile").write_text("check:\n\t@false\napplications:\n\t@true\n")
        t,digest=archive(d);r=subprocess.run(cmd+["--archive",str(t),"--sha256",digest,"--output",str(d/"fail")],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        assert r.returncode!=0 and (d/"fail/first/full.log").is_file() and not (d/"fail/reproduction.json").exists() and not (d/"fail/second/full.log").exists()
    print("PASS synthetic runner sequencing: two fresh invocations; build failure leaves no success receipt")
if __name__=="__main__":main()
