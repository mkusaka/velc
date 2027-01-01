#!/usr/bin/env python3
"""commands.py TREE OUT JOBS [REGEX]: run every command of `make check` by itself.

OUT is JSON; outside CI a second run repeats only what did not pass. Environment: LIMIT,
seconds for one command; ONLY, a JSON list of commands; TARGETS, make targets;
SHARD, K/N for every Nth command from the Kth on. Fails if a command does.
Mutant commands retain their full captured output in OUT."""
import concurrent.futures as cf, json, os, re, subprocess, sys, threading, time
lock = threading.Lock()
tree, out, workers = sys.argv[1], sys.argv[2], int(sys.argv[3])
pattern = re.compile(sys.argv[4] if len(sys.argv) > 4 else "")
only = os.environ.get("ONLY")
if os.environ.get("CI") and os.path.lexists(out):
    os.unlink(out)
text = subprocess.run(["make", "-n", "-k", "-o", "build", "-o", "fallback", "-o", "refs", *os.environ.get("TARGETS", "check").split()],
                      cwd=tree, stdout=subprocess.PIPE, text=True, check=True).stdout
lines, held = [], ""
for line in text.splitlines():
    held += line + "\n"
    if line.endswith("\\"):
        continue
    lines.append(held.strip()); held = ""
todo = [c for c in dict.fromkeys(lines) if pattern.search(c) and not c.startswith("make[")]
if only:
    todo = json.load(open(only))
if "SHARD" in os.environ:
    k, n = map(int, os.environ["SHARD"].split("/"))
    todo = todo[k::n]
done = json.load(open(out)) if os.path.exists(out) else {}
def run(c):
    if c in done and done[c]["code"] == 0:
        return
    t = time.time()
    full = "verification/mutants.py" in c
    try:
        r = subprocess.run(["bash", "-euo", "pipefail", "-c", c], cwd=tree, capture_output=True, text=True, errors="replace",
                           stdin=subprocess.DEVNULL, timeout=float(os.environ.get("LIMIT", 600)))
        stdout, stderr = r.stdout, r.stderr
        code, tail = r.returncode, (stdout[-1500:] + stderr[-2500:])
        if c == 'bash tests/strtod/scan-size-paired.sh':
            print(r.stdout, flush=True)
        same = [x for x in r.stdout.splitlines() if x.startswith("same failure as musl:")]
        # What a command that passes left out must be seen.
        left = [x for x in r.stdout.splitlines() if x.startswith("not run ")]
    except subprocess.TimeoutExpired as timeout:
        code, tail, same, left = "timeout", "", [], []
        stdout = (timeout.stdout or b"").decode(errors="replace")
        stderr = (timeout.stderr or b"").decode(errors="replace")
    with lock:
        done[c] = {"code": code, "seconds": round(time.time() - t, 1), "tail": tail if code else "", "same failure as musl": same}
        if full:
            done[c].update(stdout=stdout, stderr=stderr)
        print(code, done[c]["seconds"], c.replace("\n", " ")[:150], *("\n    " + x for x in left), flush=True)
        json.dump(done, open(f"{out}.{os.getpid()}", "w"), indent=1); os.replace(f"{out}.{os.getpid()}", out)
# Keep the timing-sensitive cases out of the parallel pool, after shard selection.
alone = [c for c in todo if 'tests/musl-bugs/check.sh' in c]
for c in alone:
    run(c)
with cf.ThreadPoolExecutor(workers) as pool:
    list(pool.map(run, (c for c in todo if c not in alone)))
bad = [c for c in todo if done[c]["code"] != 0]
# Neither passed nor failed: the machine makes musl fail in the same way (tests/upstream/check.py).
same = [c for c in todo if done[c]["code"] == 0 and done[c].get("same failure as musl")]
print(f"{len(todo)} commands, {len(todo) - len(bad) - len(same)} pass, {len(bad)} fail" + (f", {len(same)} with the same failure as musl" if same else ""))
for c in same:
    print("\n".join(done[c]["same failure as musl"]))
for c in bad:
    print(f"\n== {done[c]['code']} after {done[c]['seconds']} s: {c}\n{done[c]['tail']}")
sys.exit(bool(bad) or not todo)
