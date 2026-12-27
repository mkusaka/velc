#!/usr/bin/env python3
"""Fail closed for a pinned, mandatory subset of upstream libc-test."""
import argparse, hashlib, json, os, pathlib, re, resource, shutil, subprocess

PIN="18e28496adee3d84fefdda6efcb9c5b8996a2398"
PLAN={
 "dlopen:dynamic": ("dlopen", "dlopen_dso"),
 "tls_align_dlopen:dynamic": ("tls_align_dlopen", "tls_align_dso"),
 "pthread_tsd:static": ("pthread_tsd", None),
 "pthread_tsd:dynamic": ("pthread_tsd", None),
}
PHASES=("compile","link","ownership","run")
CORE_PLAN=PLAN.copy()
EXPANDED_PLAN={
 **{f"iconv-roundtrips:{mode}":("iconv-roundtrips",None) for mode in ("static","dynamic")},
 **{f"{name}:{kind}":(name,None) for name in ('regex-bracket-icase', 'regex-negated-range', 'regexec-nosub', 'regex-backref-0', 'regex-ere-backref', 'regex-escaped-high-byte') for kind in ("static","dynamic")},
 "tls_init_dlopen:dynamic": ("tls_init_dlopen","tls_init_dso"),
 **{f"{name}:{kind}":(name,None) for name in (
   "tls_local_exec","tls_init","pthread_mutex","pthread_cond","pthread_condattr_setclock",
   "pthread_once-deadlock","pthread_rwlock-ebusy")
   for kind in ("static","dynamic")}
}
# Separate the release-mandatory list from the wider, intentionally honest
# diagnostic population; never infer all libc-test functional cases passed.
FUNCTIONS = "basename dirname clock_gettime env fnmatch qsort setjmp strftime string string_memcpy string_memmem string_memset string_strchr string_strcspn string_strstr strtod strtod_long strtof strtol wcsstr".split()
FUNCTIONS.extend(("snprintf","sscanf","stat","clocale_mbfuncs","strtod_simple","wcstol","search_hsearch","search_lsearch","search_insque","search_tsearch"))
FUNCTIONS.extend(('argv', 'fdopen', 'fcntl', 'mbc', 'utime', 'time', 'sem_init', 'tls_local_exec', 'spawn', 'sscanf_long'))
FUNCTIONS.extend(('random','inet_pton','memstream','ungetc','fscanf','iconv_open'))
FUNCTIONS.extend(('swprintf','strtold'))
SCREEN = list(FUNCTIONS)
def native_plan(names):
 return {f"{name}:{mode}":(name,None) for name in names for mode in ("static","dynamic")}
REGRESSIONS={"iconv-roundtrips"}|set(('regex-bracket-icase', 'regex-negated-range', 'regexec-nosub', 'regex-backref-0', 'regex-ere-backref', 'regex-escaped-high-byte'))|{"pthread_condattr_setclock","pthread_once-deadlock","pthread_rwlock-ebusy"}
VALUE_REGRESSIONS = ('strverscmp', 'iswspace-null', 'wcsstr-false-negative', 'lrand48-signextend', 'mkdtemp-failure', 'mkstemp-failure', 'uselocale-0',)
REGRESSIONS.update(VALUE_REGRESSIONS)
EDGE_MATH = ('fenv', 'fpclassify', 'isless')
EDGE_REGRESSIONS = ('statvfs', 'syscall-sign-extend')
REGRESSIONS.update(EDGE_REGRESSIONS)
ISOLATED_REGRESSIONS = ('inet_ntop-v4mapped', 'malloc-0', 'execle-env', 'rlimit-open-files', 'sigaltstack')
REGRESSIONS.update(ISOLATED_REGRESSIONS)
ISOLATED_NAMES = ISOLATED_REGRESSIONS + ('vfork',)
ISOLATED_PLAN = native_plan(ISOLATED_NAMES)
EDGE_NATIVE = ('tgmath',) + EDGE_REGRESSIONS
EDGE_PLAN = {**native_plan(EDGE_NATIVE), **{f"{n}:dynamic":(n,None) for n in EDGE_MATH}}
EDGE_DIAGNOSTIC_PLAN = native_plan(("strptime",))
EDGE_NAMES = set(EDGE_MATH + EDGE_NATIVE + ("strptime",))
def source(n):
 if n in EDGE_MATH: return f'src/math/{n}.c'
 return f"src/{'regression' if n in REGRESSIONS else 'functional'}/{n}.c"
def files_for(plan):
 return tuple(source(n) for n in sorted({n for pair in plan.values() for n in pair if n}))+("src/common/print.c","src/common/path.c","src/common/test.h") + (("src/common/rand.c",) if ("qsort",None) in plan.values() else ()) + (("src/common/setrlim.c",) if ("sscanf_long",None) in plan.values() else ()) + (("src/common/mtest.h","src/common/mtest.c") if any(n in EDGE_MATH for n,_ in plan.values()) else ())
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def verdict(report):
 rows=report.get("cases",{})
 return set(rows)==set(PLAN) and all(
     set(rows[n])=={"musl","velc"} and all(
       set(rows[n][v])==set(PHASES)
       and all(rows[n][v][p].get("ok") is True for p in PHASES)
       and rows[n][v]["run"].get("returncode")==0
       and rows[n][v]["run"].get("stdout")==rows[n][v]["run"].get("stderr")==""
       for v in ("musl","velc"))
     for n in PLAN)
# Known non-passes: both pinned runtimes fail the same two strptime assertions.
# Keep this oracle separate from the strict suite so a matched diagnostic is
# never counted as a passing runtime case.
STRPTIME_DIAGNOSTIC = (
 'src/functional/strptime.c:36: "%s": for "683078400" expected 1991-08-25T00:00:00 but got 1900-01-00T00:00:00\n'
 'src/functional/strptime.c:47: "%z": failed to parse "-06"\n'
)
def diagnostic_verdict(report):
 rows=report.get("cases",{})
 return (report.get("suite")=="runtime-edge-diagnostic"
     and set(rows)==set(EDGE_DIAGNOSTIC_PLAN)
     and all(set(row)=={"musl","velc"}
       and all(set(row[side])==set(PHASES)
         and all(row[side][p].get("ok") is True for p in ("compile","link","ownership"))
         and row[side]["run"].get("ok") is False
         and row[side]["run"].get("returncode")==1
         and row[side]["run"].get("stdout")==STRPTIME_DIAGNOSTIC
         and row[side]["run"].get("stderr")==""
         for side in ("musl","velc"))
       for row in rows.values()))

# The test gives its handler a stack of SIGSTKSZ. Where the processor has more
# state to save, as AT_MINSIGSTKSZ tells, the kernel refuses this stack, so musl
# fails as well. That is no pass: the report keeps "ok": false and names the
# cases, and commands.py counts them apart. Every other result stays a failure.
TEST_STACK = 8192
AT_MINSIGSTKSZ = 51
SMALL_STACK_LINES = (
 "42: sigaltstack(&ss, 0) failed: Out of memory",
 "24: signal handler was not invoked on the altstack",
 "28: ss_flags is not SS_ONSTACK in the signal handler",
)
SAME_FAILURE = "same failure as musl:"
def smallest_signal_stack():
 words=memoryview(pathlib.Path("/proc/self/auxv").read_bytes()).cast("N")
 return dict(zip(words[::2],words[1::2])).get(AT_MINSIGSTKSZ,0)
def same_failures(report):
 """The cases that fail as in musl on such a processor, or none if anything else is wrong."""
 rows=report.get("cases",{})
 same=[n for n in PLAN if n in ("sigaltstack:static","sigaltstack:dynamic") and report.get("suite")=="isolated-abi"
     and report.get("smallest_signal_stack",0)>TEST_STACK and n in rows and set(rows[n])=={"musl","velc"}
     and all(set(rows[n][v])==set(PHASES) and all(rows[n][v][p].get("ok") is True for p in ("compile","link","ownership"))
       and rows[n][v]["run"].get("ok") is False and rows[n][v]["run"].get("returncode")==1
       and rows[n][v]["run"].get("stderr")=="" and rows[n][v]["run"].get("stdout")==report.get("small_stack_output")
       for v in ("musl","velc"))]
 passed={"cases":{n:({v:{p:({"ok":True,"returncode":0,"stdout":"","stderr":""} if p=="run" else {"ok":True}) for p in PHASES} for v in ("musl","velc")} if n in same else row) for n,row in rows.items()}}
 return same if verdict(passed) else []
def same_failure_self_test():
 import copy
 text="".join(f"/x/src/regression/sigaltstack.c:{line}\n" for line in SMALL_STACK_LINES)
 right={"ok":True,"returncode":0,"stdout":"","stderr":""}
 good={"suite":"isolated-abi","smallest_signal_stack":11952,"small_stack_output":text,"cases":{n:{s:{p:(dict(right) if p=="run" else {"ok":True}) for p in PHASES} for s in ("musl","velc")} for n in PLAN}}
 assert verdict(good) and same_failures(good)==[]
 both=("sigaltstack:static","sigaltstack:dynamic")
 for n in both:
  for s in ("musl","velc"): good["cases"][n][s]["run"]={"ok":False,"returncode":1,"stdout":text,"stderr":""}
 assert not verdict(good) and same_failures(good)==list(both)
 other=next(n for n in PLAN if n not in both)
 def small(r): r["smallest_signal_stack"]=TEST_STACK
 def unknown(r): del r["smallest_signal_stack"]
 def only_velc(r): r["cases"][both[0]]["musl"]["run"]=dict(right)
 def only_musl(r): r["cases"][both[0]]["velc"]["run"]=dict(right)
 def other_line(r): r["cases"][both[0]]["velc"]["run"]["stdout"]=text.replace(":28:",":29:")
 def other_text(r):
  for v in ("musl","velc"): r["cases"][both[0]][v]["run"]["stdout"]=text+"more\n"
 def on_stderr(r): r["cases"][both[0]]["velc"]["run"]["stderr"]="more"
 def code(r): r["cases"][both[0]]["velc"]["run"]["returncode"]=2
 def timeout(r): r["cases"][both[0]]["velc"]["run"]={"ok":False,"error":"timeout"}
 def not_owned(r): r["cases"][both[0]]["velc"]["ownership"]["ok"]=False
 def omitted(r): del r["cases"][both[0]]
 def another(r):
  for v in ("musl","velc"): r["cases"][other][v]["run"]={"ok":False,"returncode":1,"stdout":text,"stderr":""}
 changes=(small,unknown,only_velc,only_musl,other_line,other_text,on_stderr,code,timeout,not_owned,omitted,another)
 for change in changes:
  bad=copy.deepcopy(good); change(bad)
  assert same_failures(bad)==[] and not verdict(bad),change.__name__
 print(f"same failure as musl, negative controls: {len(changes)}/{len(changes)} rejected")

def diagnostic_self_test():
 import copy
 good={"suite":"runtime-edge-diagnostic","cases":{
     n:{side:{p:({"ok":False,"returncode":1,"stdout":STRPTIME_DIAGNOSTIC,"stderr":""}
        if p=="run" else {"ok":True}) for p in PHASES} for side in ("musl","velc")}
     for n in EDGE_DIAGNOSTIC_PLAN}}
 assert diagnostic_verdict(good)
 assert not verdict(good)
 for mode in ("omitted-role","rc-zero","changed-line","extra-output","wrong-stderr","wrong-elf"):
  a=copy.deepcopy(good)
  key=next(iter(EDGE_DIAGNOSTIC_PLAN))
  row=a["cases"][key]["velc"]
  if mode=="omitted-role": del a["cases"][key]
  elif mode=="rc-zero": row["run"]["returncode"]=0
  elif mode=="changed-line": row["run"]["stdout"]=STRPTIME_DIAGNOSTIC.replace(":36:",":37:")
  elif mode=="extra-output": row["run"]["stdout"]+="extra line\n"
  elif mode=="wrong-stderr": row["run"]["stderr"]="unexpected"
  elif mode=="wrong-elf": row["ownership"]["ok"]=False
  assert not diagnostic_verdict(a),mode
 print("strptime exact diagnostic oracle negative controls: 6/6 rejected")

def cmd(argv,cwd):
 try:
  p=subprocess.run(list(map(str,argv)),cwd=cwd,env={"PATH":"/usr/bin:/bin","LC_ALL":"C","TZ":"UTC"},capture_output=True,text=True,errors="replace",timeout=12)
  return {"argv":list(map(str,argv)),"ok":p.returncode==0,"returncode":p.returncode,"stdout":p.stdout,"stderr":p.stderr}
 except (OSError,subprocess.TimeoutExpired) as e: return {"ok":False,"error":str(e)}
def group(calls):
 return {"ok":all(r["ok"] for r in calls),"commands":calls} if calls else {"ok":False,"error":"not executed"}
def run_case(k,n,plugin,base,candidate,src,out,neg):
 d=out/k.replace(":","-"); f=d/"src"/"functional"; f.mkdir(parents=True)
 cc=base/"bin/musl-gcc"; musl=base/"lib/libc.so"; velc=candidate/"libc.so"
 chosen=d/"chosen"; main=f/n
 rows={v:{p:{"ok":False,"error":"prerequisite did not pass"} for p in PHASES} for v in ("musl","velc")}
 opts=["-O2","-fPIC","-I",src/"src/common"]
 if n in EDGE_NAMES or n in ISOLATED_NAMES: opts += ["-std=c99", "-D_POSIX_C_SOURCE=200809L", "-fno-builtin", "-frounding-math"]
 if n=="strptime": opts.append(f"-fmacro-prefix-map={src}/=")
 if n=="tls_local_exec":opts.append("-ftls-model=local-exec")
 names=[source(n),"src/common/print.c"]
 if n in EDGE_MATH: names.append("src/common/mtest.c")
 if n=="qsort": names.append("src/common/rand.c")
 if n=="sscanf_long": names.append("src/common/setrlim.c")
 if n=="dlopen": names.append("src/common/path.c")
 obj=[d/(pathlib.Path(x).stem+".o") for x in names]
 compile=[cmd([cc,*opts,"-c",src/a,"-o",b],d) for a,b in zip(names,obj)]
 if plugin:
  so=f/(plugin+".so"); po=d/(plugin+".o")
  compile.append(cmd([cc,*opts,"-DSHARED","-c",src/source(plugin),"-o",po],d))
 c=group(compile)
 for row in rows.values(): row["compile"]=c
 if not c["ok"]: return rows
 dynamic=k.endswith(":dynamic")
 same=None
 for side,row in rows.items():
  this=main if dynamic else f/(n+"-"+side)
  if dynamic:
   if same is None:
    calls=[cmd([cc,"-pie",f"-Wl,--export-dynamic,--dynamic-linker,{chosen}",*obj,"-o",main],d)]
    if plugin: calls.append(cmd([cc,"-shared",po,"-o",so],d))
    same=group(calls)
   row["link"]=same
  else:
   args=[cc,"-static","-no-pie",*obj,"-o",this] if side=="musl" else ["ld","-static","-z","noexecstack",candidate/"crt1.o",*obj,candidate/"libvelc.a","-o",this]
   row["link"]=group([cmd(args,d)])
  if not row["link"]["ok"]: continue
  headers=cmd(["readelf","-lW",this],d)
  dyn=cmd(["readelf","-dW",this],d)
  provider=musl if side=="musl" else velc
  deps=re.findall(r"\(NEEDED\).*?\[(.*?)\]",dyn.get("stdout",""))
  own = headers["ok"] and dyn["ok"]
  if dynamic:
   provider_dyn=cmd(["readelf","-dW",provider],d)
   own &= provider_dyn["ok"] and not re.search(r"\(NEEDED\)",provider_dyn.get("stdout",""))
   own &= ("[Requesting program interpreter: "+str(chosen)+"]" in headers["stdout"] and deps==["libc.so"] and provider.is_file())
   if plugin:
    pd=cmd(["readelf","-dW",so],d)
    own &= pd["ok"] and all(dep=="libc.so" for dep in re.findall(r"\(NEEDED\).*?\[(.*?)\]",pd.get("stdout","")))
   if not own:
    row["ownership"]={"ok":False,"headers":headers,"dynamic":dyn,"needed":deps}; continue
   chosen.unlink(missing_ok=True)
   chosen.symlink_to(provider)
   own &= chosen.resolve()==provider.resolve()
  else:
   undef=cmd(["nm","-u",this],d)
   own &= not re.search(r"^\s*(INTERP|DYNAMIC)\s",headers["stdout"],re.M) and not deps and undef["ok"] and not undef["stdout"].strip()
  row["ownership"]={"ok":bool(own),"mode":"private PT_INTERP" if dynamic else "direct static","elf_sha256":sha(this),"provider_sha256":sha(provider if dynamic else base/"lib/libc.a" if side=="musl" else candidate/"libvelc.a"),"needed":deps,"dso_sha256":sha(so) if dynamic and plugin else None}
  if not own:continue
  row["run"]=cmd(["/bin/sh","-c","exit 19"] if neg and side=="velc" and k==next(iter(PLAN)) else [this],d)
  row["run"]["ok"] &= (row["run"].get("stdout")==row["run"].get("stderr")=="")
 return rows
def gate_self_test():
 good={"cases":{n:{s:{p:({"ok":True,"returncode":0,"stdout":"","stderr":""} if p=="run" else {"ok":True}) for p in PHASES} for s in ("musl","velc")} for n in PLAN}}
 assert verdict(good)
 import copy
 for mode in ("omitted","skipped","nonzero","output","baseline_failure","timeout"):
  b=copy.deepcopy(good); n=next(iter(PLAN))
  if mode=="omitted":b["cases"].pop(n)
  elif mode=="skipped":b["cases"][n]["velc"]["run"]={"ok":False,"error":"skip"}
  elif mode=="nonzero":b["cases"][n]["velc"]["run"]["returncode"]=19
  elif mode=="output":b["cases"][n]["velc"]["run"]["stdout"]="FAIL"
  elif mode=="baseline_failure":b["cases"][n]["musl"]["compile"]["ok"]=False
  elif mode=="timeout":b["cases"][n]["velc"]["run"]={"ok":False,"error":"timeout"}
  assert not verdict(b),mode
 print("strict gate negative controls: 6/6 rejected")
def main():
 global PLAN
 resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
 p=argparse.ArgumentParser()
 p.add_argument("--self-test",action="store_true")
 p.add_argument("--suite",choices=("core","expanded","functions","screen","regression-values","runtime-edge","runtime-edge-diagnostic","isolated-abi"),default="core")
 p.add_argument("--verify-report",type=pathlib.Path)
 p.add_argument("--negative-run", action="store_true")
 for k in ("src","musl","candidate","out"):p.add_argument("--"+k,type=pathlib.Path)
 a=p.parse_args()
 PLAN={"core":CORE_PLAN,"expanded":EXPANDED_PLAN,"functions":native_plan(FUNCTIONS),"screen":native_plan(SCREEN),"regression-values":native_plan(VALUE_REGRESSIONS),"runtime-edge":EDGE_PLAN,"runtime-edge-diagnostic":EDGE_DIAGNOSTIC_PLAN,"isolated-abi":ISOLATED_PLAN}[a.suite]
 check_known_diagnostics = a.suite=="runtime-edge-diagnostic"
 report_predicate = diagnostic_verdict if check_known_diagnostics else verdict
 if a.self_test:
  (diagnostic_self_test if check_known_diagnostics else same_failure_self_test if a.suite=="isolated-abi" else gate_self_test)();return 0
 if a.verify_report:return 0 if report_predicate(json.loads(a.verify_report.read_text())) else 1
 if not all(getattr(a,k) for k in ("src","musl","candidate","out")):p.error("need --src --musl --candidate --out")
 s,b,c,d=[getattr(a,k).resolve() for k in ("src","musl","candidate","out")]
 d.mkdir(parents=True,exist_ok=False)
 hashes=json.loads(pathlib.Path(__file__).with_name("source-lock.json" if a.suite=="core" else f"source-lock-{a.suite}.json").read_text())
 if hashes.get("commit")!=PIN or set(hashes.get("files",{}))!=set(files_for(PLAN)) or any(sha(s/f)!=h for f,h in hashes["files"].items()):raise SystemExit("pinned public input mismatch")
 snap=d/"candidate";snap.mkdir()
 for name in ("crt1.o","libvelc.a","libc.so"):
  shutil.copyfile(c/name,snap/name)
  os.chmod(snap/name,0o755 if name.endswith(".so") else 0o644)
 musl_loader=b/"lib/libc.so"
 version=cmd([musl_loader],d)
 if "musl libc (x86_64)\nVersion 1.2.6\n" not in version.get("stderr",""):raise SystemExit("reference loader is not musl 1.2.6 x86_64")
 ref={name:sha(b/"lib"/name) for name in ("libc.so","libc.a","Scrt1.o","crt1.o")}
 report={"suite":a.suite,"baseline_musl_version":"1.2.6","baseline_sha256":ref,"upstream_commit":PIN,"tests_hashes":hashes["files"],"cases":{}}
 for k,(n,plugin) in PLAN.items(): report["cases"][k]=run_case(k,n,plugin,b,snap,s,d,a.negative_run)
 if ref!={name:sha(b/"lib"/name) for name in ref}:raise SystemExit("reference artifacts changed during replay")
 report["ok"]=verdict(report)
 report["smallest_signal_stack"]=smallest_signal_stack()
 report["small_stack_output"]="".join(f"{s/source('sigaltstack')}:{line}\n" for line in SMALL_STACK_LINES)
 report["same_failure_as_musl"]=same=same_failures(report)
 if check_known_diagnostics: report["exact_expected_diagnostics"]=diagnostic_verdict(report)
 (d/"report.json").write_text(json.dumps(report,indent=2))
 for k,r in report["cases"].items():print(k,*(side+":"+"/".join(p for p,info in row.items() if not info["ok"]) for side,row in r.items()))
 for k,r in report["cases"].items():
  for side,row in r.items():
   for p,info in row.items():
    if not info["ok"] and (info.get("stdout") or info.get("stderr")):print(f"{k} {side} {p}: exit {info.get('returncode')}\n{info['stdout']}{info['stderr']}".rstrip())
 if check_known_diagnostics and report["exact_expected_diagnostics"]:
  print("strptime: two known diagnostic roles matched; both runtime sides returned 1")
 for n in same: print(SAME_FAILURE,n,f"(AT_MINSIGSTKSZ {report['smallest_signal_stack']}, stack of the test {TEST_STACK})")
 passed=report_predicate(report)
 if passed and not check_known_diagnostics: print(f"PASS upstream strict {a.suite} {c.name}")
 return 0 if passed or same else 1
if __name__=="__main__":raise SystemExit(main())
