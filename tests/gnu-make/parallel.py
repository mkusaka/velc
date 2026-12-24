#!/usr/bin/env python3
"""Exercise original GNU Make's recursive pipe jobserver, not a shell or a simulator."""
from pathlib import Path
import json,os,subprocess,sys,shutil,hashlib
build,core,out=map(lambda x:Path(x).resolve(),sys.argv[1:4]); musl=Path(os.environ["MUSL_PREFIX"])
def need(ok,msg):
    if not ok: raise ValueError(msg)
def h(p):return hashlib.sha256(p.read_bytes()).hexdigest()
TOP="""SHELL := ./dispatch
.SHELLFLAGS := -c
.DELETE_ON_ERROR:
.PHONY: recurse
all: combined
combined: recurse right.out
	@combine
recurse:
	+@nested
right.out:
	+@right
partial.out:
	@controlled-failure
"""
SUB="""SHELL := ./dispatch
.SHELLFLAGS := -c
left.out:
	+@left
"""
report=[];transcripts=[]
for provider,so in (("musl",musl/"lib/libc.so"),("velc",core/"libc.so")):
    loader=build/"loader";loader.unlink(missing_ok=True);loader.symlink_to(so)
    for form in ("static","owned"):
        w=build/("dag-"+provider+"-"+form);w.mkdir();(w/"home").mkdir();(w/"tmp").mkdir()
        app=build/("make-owned" if form=="owned" else "make-sdk-musl" if provider=="musl" else "make-native")
        (w/"make").symlink_to(app);(w/"dispatch").symlink_to(build/("parallel-"+provider))
        (w/"Makefile").write_text(TOP);(w/"child.mk").write_text(SUB)
        env={"LC_ALL":"C","PATH":"/nonexistent","HOME":str(w/"home"),"TMPDIR":str(w/"tmp")}
        def run(*args,rc=0):
            p=subprocess.run(["./make","-s","-rR","--jobserver-style=pipe",*args],
                             cwd=w,env=env,capture_output=True,timeout=15)
            need(p.returncode==rc,(provider,form,args,p.returncode,p.stderr.decode(errors="replace")))
            return (p.stdout,p.stderr)
        events=[]
        events.append(run("-j2","all"))
        expected={"left.out":b"left result\n","right.out":b"right result\n",
                  "started.left":b"ready\n","started.right":b"ready\n","combined":b"result from two prerequisites\n"}
        for n,data in expected.items():need((w/n).read_bytes()==data,(n,"initial"))
        # The recursive target is phony; its original inner make must see left.out as fresh.
        events.append(run("-j2","recurse"))
        for n in expected:need((w/n).read_bytes()==expected[n],(n,"unchanged"))
        # A normal non-recursive -j2 goal must pass the worker's error back and
        # remove its partially created target. No shell metacharacters or outside files.
        events.append(run("-j2","partial.out",rc=2))
        need(not (w/"partial.out").exists(),"failed target was not deleted")
        need(b"17" in events[2][1] and b"partial.out" in events[2][1], "missing real worker exit diagnostic")
        # Negative control on the very same worker: a job with an otherwise
        # valid jobserver must not attest overlap in the absence of its peer.
        isolated=w/"no-peer";isolated.mkdir()
        for name in ("dispatch","make"): (isolated/name).symlink_to((w/name).resolve())
        (isolated/"Makefile").write_text(SUB)
        p=subprocess.run(["./make","-s","-rR","--jobserver-style=pipe","-j2","left.out"],
                         cwd=isolated,env=env,capture_output=True,timeout=15)
        need(p.returncode==2 and b"54" in p.stderr and (isolated/"started.left").is_file()
             and not (isolated/"left.out").exists() and not (isolated/"started.right").exists(), "unstaged peer admitted")
        events.append((p.stdout,p.stderr))
        if transcripts:need(events==transcripts[0],"GNU Make stdout/stderr drift")
        transcripts.append(events)
        report.append({"provider":provider,"form":form,"original_make_sha256":h(app),"partial_exit":2,"unpaired_worker_exit":54,
                       "files":{n:h(w/n) for n in expected}})
need(report[1]["original_make_sha256"]==report[3]["original_make_sha256"],"PIE inputs differ")
(out/"parallel.json").write_text(json.dumps({"scope":"original 4.4.1 recursive -j2 pipe jobserver; private allowlisted recipe dispatcher; no shell/ambient command execution","rows":report},indent=2)+"\n")
print("PASS GNU Make recursive -j2: real shared pipe descriptors, overlapping child goals, fresh subgoal and failed-target deletion; same SDK objects on two static providers and identical PIE")
