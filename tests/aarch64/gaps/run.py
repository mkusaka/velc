#!/usr/bin/env python3
"""Compare the symbol-gap functions of velc with the pinned musl on AArch64.

Every C source is compiled once against the musl headers; the same object is
linked against pure musl and against a prefix made by tools/aarch64/sdk.py, so
only the C library differs. FIXED has the answers that musl cannot give.

Each output line is one record. Both programs run under the same conditions in
private namespaces; only loopback addresses and temporary files are used.
"""
import argparse
import collections
import concurrent.futures
import difflib
import json
import pathlib
import platform
import re
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
NS = ["unshare", "-Urnmui", "--propagation", "private"]
ROOT = ["sudo", "-n", "unshare", "-nmui", "--propagation", "private"]
ETC = ["sh", "-c", 'mount -t tmpfs etc /etc && exec "$0"']
RUN = ["sh", "-c", 'mount -t tmpfs etc /etc && mount -t tmpfs run /run && exec "$0"']
DEV = ["sh", "-c", 'mount -t tmpfs dev /dev && exec "$0"']
NET = ["sh", "-c", """
ip link set lo up; ip link add dum0 address 02:00:00:00:00:01 type dummy; ip link add fifteencharsxxx address 02:00:00:00:00:02 type dummy
ip addr add 10.5.0.1/20 brd 10.5.15.255 dev dum0; ip addr add 10.5.9.1 peer 10.5.9.2/32 dev dum0 label dum0:x
ip addr add 2001:db8::5/61 dev dum0 nodad; ip addr add fe80::5/64 dev dum0 nodad; ip link set dum0 up
exec "$0" """]
TRACE = ["strace", "-qq", "-s", "6000", "-e", "trace=write,writev", "-e", "signal=none"]
# test: command prefix. A second word in the name is the argument of the program.
# Without a prefix resolver.sh runs the program next to a name server.
TESTS = {
    "crypt": [],
    "wordexp": [],  # musl defines wordfree in the same archive member
    "shadow": [*NS, *ETC],
    "names": [],
    "patterns": [],
    "catalogs": [],
    "bounds": [],
    "bounds padding": [],
    "admin": [*NS, "-pf", "--mount-proc"],
    "ids": [*ROOT, "-pf", "--mount-proc"],
    "clone": [],
    "files": [],
    "aio": [],
    **{f"writes {mode}": TRACE for mode in ("dprintf", "stderr", "stdout", "small", "line", "rest")},
    "mq": [],
    "ifaddr": [*NS, *NET],
    "resolver": None,
    "cancel": [*NS, *ETC],
    "points": [*NS, *ETC],
    "forks": [],
    "mounts": [],
    "cookies": [],
    "blocks": [],
    "addrinfo": None,
    "accounts": [*NS, *RUN],
    "spawn": [],
    "fallbacks": ROOT,
    "globs": [],
    "options": [],
    "queries": [],
    "compress": [],
    "dirs": [],
    "environ": [],
    "logging": [*NS, *DEV],
    "texts": [],
    "formats": [],
    "calendar": [],
    "translations": [],
    "translations circles": [],
    "charsets": [],
    "streams": [],
    "timers": [],
    "characters": [],
    "clocks": [],
    "hexfloats": [],
    "multibyte": [],
    "locks": [*ROOT, "-pf", "--mount-proc"],
    "pages": [],
    "own": [],
    "loader": [],
}


def circle(name, ends=()):
    """A format that names itself is a conversion that fails."""
    lines = [f"{name} 1"]
    for f in ("<%c>", "<%x>", "<%X>", "<%r>", "%c%c", "%110c", "%+7x"):
        before = "<" if f[0] == "<" else ""
        lines.append(ends[f] if f in ends else f"{f} 0 [{before}] 0 [{before}] 0")
    return lines


# What velc has to print where musl does not end or is wrong. musl does not run these.
FIXED = {
    "bounds padding": ["after 0 1 0", "after 1 1 0", "after 2 1 0", "exit 0"],
    "translations circles": [
        *circle("circle0"), *circle("circle1"),
        *circle("circle2", {"<%X>": "<%X> 4 [<23>] 4 [<23>] 4"}), "exit 0"],
    # The child of musl writes to a line that the parent's getline has released.
    "mounts": [
        "alone: first /1 t o 1 2",
        "idle: a /a t o 5 6", "idle: b c /b t o 7 8", "idle: exit 0 signal 0",
        "released: a /a t o 5 6", "released: b c /b t o 7 8", "released: exit 0 signal 0",
        "grown: xxxxxxxxxxxx /2 t o 3 4",
        "waiting: a /a t o 5 6", "waiting: b c /b t o 7 8", "waiting: exit 0 signal 0",
        "late: half /h t o 1 1", "after: a /a t o 5 6", "exit 0"],
}


def run(argv, **kw):
    return subprocess.run([str(a) for a in argv], capture_output=True, text=True,
                          errors="backslashreplace", stdin=subprocess.DEVNULL, **kw)


def compile_test(work, musl, test):
    obj = work / f"test-{test}.o"
    r = run(["gcc", "-std=gnu11", "-O1", "-fno-builtin", "-w", "-nostdinc", "-isystem", musl / "include",
             "-idirafter", "/usr/include", "-idirafter", "/usr/include/aarch64-linux-gnu", "-c", HERE / f"{test}.c", "-o", obj])
    if r.returncode:
        raise SystemExit(r.stderr)


def one_side(work, side, lib, name):
    test, *arguments = name.split()
    place = pathlib.Path(tempfile.mkdtemp(prefix=f"{side}-{test}-", dir=work))
    place.chmod(0o755)
    exe = place / test
    ends = [lib / "crti.o", lib / "crtn.o"] if side == "musl" else []
    r = run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", *ends[:1], work / f"test-{test}.o",
             "-Wl,--start-group", lib / "libc.a", "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1:]])
    if r.returncode:
        return ["link failed", *r.stderr.splitlines()]
    prefix = TESTS[name]
    command = [*prefix, exe, *arguments] if prefix is not None else [
        *NS, "bash", HERE / "resolver.sh", test, exe, HERE / "dns.py", place]
    try:
        r = run(command, timeout=240, env={"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL": "C"})
        lines = (r.stdout + r.stderr).splitlines() + [f"exit {r.returncode}"]
    except subprocess.TimeoutExpired as e:
        lines = (e.stdout or b"").decode(errors="backslashreplace").splitlines() + ["timeout"]
    return [re.sub(r"/tmp/(gap|adm|aio)[A-Za-z0-9]{6}", "TMP", x.replace(str(place), "PLACE")) for x in lines]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    p.add_argument("--jobs", type=int, default=6, help="tests that run at the same time")
    p.add_argument("--out", type=pathlib.Path)
    p.add_argument("--show", type=int, default=12)
    p.add_argument("only", nargs="*")
    a = p.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    if unknown := set(a.only) - set(TESTS) - {n.split()[0] for n in TESTS}:
        raise SystemExit(f"no such tests: {sorted(unknown)}")
    names = [n for n in TESTS if not a.only or n in a.only or n.split()[0] in a.only]
    report = {}
    with tempfile.TemporaryDirectory(prefix="velc-gaps-") as work, \
            concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        work = pathlib.Path(work)
        work.chmod(0o755)
        list(pool.map(lambda t: compile_test(work, a.musl, t), {n.split()[0] for n in names}))
        # The two sides of one test follow each other.
        def both(name):
            if name in FIXED:
                return FIXED[name], one_side(work, "velc", a.velc, name), 0
            left, right = one_side(work, "musl", a.musl / "lib", name), one_side(work, "velc", a.velc, name)
            if name == "names":  # Never retry away a terminal mismatch.
                return left, right, 0
            for again in range(4):
                if left == right:
                    return left, right, again
                left = one_side(work, "musl", a.musl / "lib", name)
            return left, right, 0
        for name, (left, right, varies) in zip(names, pool.map(both, names)):
            matcher = difflib.SequenceMatcher(None, left, right, autojunk=False)
            match = len(left) if left == right else sum(b.size for b in matcher.get_matching_blocks())
            different = max(len(left), len(right)) - match
            delta = [d for d in difflib.unified_diff(left, right, "musl", "velc", lineterm="", n=0)]
            report[name] = {"match": match, "different": different, "exit": left[-1:], "musl_reruns": varies, "delta": delta}
            print(f"{name}: match {match} different {different} ({'expected' if name in FIXED else 'musl'} {left[-1]})"
                  + (f", musl's own output varies: equal to its run {varies + 1}" if varies else ""), flush=True)
            for d in delta[:a.show]:
                print("   ", d[:300])
    # Two sides that fail alike compare nothing.
    failed = [n for n, r in report.items() if r["exit"] != ["exit 0"]]
    if failed:
        print("no success of the reference:", failed)
    total = collections.Counter()
    for r in report.values():
        total.update(match=r["match"], different=r["different"])
    print(f"tests {len(report)}: {dict(total)}")
    if a.out:
        a.out.write_text(json.dumps({"tests": report}, indent=1) + "\n")
    return bool(total["different"] or failed)


if __name__ == "__main__":
    raise SystemExit(main())
