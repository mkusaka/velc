#!/usr/bin/env python3
"""commands.py TREE OUT JOBS [REGEX]: run every command of `make check` by itself.

OUT is JSON; a second run repeats only what did not pass. Environment: LIMIT,
seconds for one command; ONLY, a JSON list of commands; TARGETS, make targets;
SHARD, K/N for every Nth command from the Kth on. Fails if a command does."""
import concurrent.futures as cf, json, os, re, subprocess, sys, threading, time
lock = threading.Lock()
tree, out, workers = sys.argv[1], sys.argv[2], int(sys.argv[3])
pattern = re.compile(sys.argv[4] if len(sys.argv) > 4 else "")
only = os.environ.get("ONLY")
text = subprocess.run(["make", "-n", "-k", "-o", "build", "-o", "fallback", "-o", "refs", *os.environ.get("TARGETS", "check").split()],
                      cwd=tree, capture_output=True, text=True).stdout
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
    try:
        r = subprocess.run(["bash", "-euo", "pipefail", "-c", c], cwd=tree, capture_output=True, text=True, errors="replace",
                           stdin=subprocess.DEVNULL, timeout=float(os.environ.get("LIMIT", 600)))
        code, tail = r.returncode, (r.stdout[-1500:] + r.stderr[-2500:])
    except subprocess.TimeoutExpired:
        code, tail = "timeout", ""
    with lock:
        done[c] = {"code": code, "seconds": round(time.time() - t, 1), "tail": tail if code else ""}
        print(code, done[c]["seconds"], c.replace("\n", " ")[:150], flush=True)
        json.dump(done, open(f"{out}.{os.getpid()}", "w"), indent=1); os.replace(f"{out}.{os.getpid()}", out)
with cf.ThreadPoolExecutor(workers) as pool:
    list(pool.map(run, todo))
bad = [c for c in todo if done[c]["code"] != 0]
print(f"{len(todo)} commands, {len(todo) - len(bad)} pass, {len(bad)} fail")
for c in bad:
    print(f"\n== {done[c]['code']} after {done[c]['seconds']} s: {c}\n{done[c]['tail']}")
sys.exit(bool(bad) or not todo)
