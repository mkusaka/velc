#!/usr/bin/env python3
"""Compare the symbol-gap functions of velc with the pinned musl on AArch64.

Every C source is compiled once against the musl headers; the same object is
linked against pure musl and against velc's own archive, so only the C library
differs. "full" links nothing but velc objects. "mixed" links one velc object
in front of musl's libc.a and is reported separately: it is not a velc pass.

Each output line is one record. Both programs run under the same conditions in
private namespaces; only loopback addresses and temporary files are used.
"""
import argparse
import collections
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
NET = ["sh", "-c", """
ip link set lo up; ip link add dum0 address 02:00:00:00:00:01 type dummy; ip link add fifteencharsxxx address 02:00:00:00:00:02 type dummy
ip addr add 10.5.0.1/20 brd 10.5.15.255 dev dum0; ip addr add 10.5.9.1 peer 10.5.9.2/32 dev dum0 label dum0:x
ip addr add 2001:db8::5/61 dev dum0 nodad; ip addr add fe80::5/64 dev dum0 nodad; ip link set dum0 up
exec "$0" """]
# test: (command prefix, objects for the mixed link)
TESTS = {
    "crypt": ([], "crypt"),
    "wordexp": ([], None),  # musl defines wordfree in the same archive member
    "shadow": ([*NS, *ETC], "shadow"),
    "names": ([], "tmpname legacy"),
    "admin": ([*NS, "-pf", "--mount-proc"], None),
    "ids": ([*ROOT, "-pf", "--mount-proc"], None),
    "clone": ([], None),
    "aio": ([], None),
    "mq": ([], "mqnotify"),
    "ifaddr": ([*NS, *NET], "ifaddr"),
    "resolver": (None, "resolver"),
}


def run(argv, **kw):
    return subprocess.run([str(a) for a in argv], capture_output=True, text=True,
                          errors="backslashreplace", stdin=subprocess.DEVNULL, **kw)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--objects", type=pathlib.Path, required=True, help="output of build.py")
    p.add_argument("--crt", type=pathlib.Path, required=True, help="velc crt1.o")
    p.add_argument("--mixed", action="store_true")
    p.add_argument("--hooks", action="store_true", help="link hooks.c: see there")
    p.add_argument("--out", type=pathlib.Path)
    p.add_argument("--show", type=int, default=12)
    p.add_argument("only", nargs="*")
    a = p.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    lib = a.musl / "lib"
    report = {}
    with tempfile.TemporaryDirectory(prefix="velc-gaps-") as work:
        work = pathlib.Path(work)
        work.chmod(0o755)
        archive = work / "libvelc.a"
        members = [o for o in sorted(a.objects.glob("*.o")) if o.stem not in ("loader", "crt1")]
        subprocess.run(["ar", "crsD", archive, *members], check=True)
        for test, (prefix, mixed) in TESTS.items():
            if a.only and test not in a.only or a.mixed and not mixed:
                continue
            obj = work / f"{test}.o"
            r = run(["gcc", "-std=gnu11", "-O1", "-fno-builtin", "-w", "-nostdinc", "-isystem",
                     a.musl / "include", "-idirafter", "/usr/include", "-idirafter",
                     "/usr/include/aarch64-linux-gnu", "-c", HERE / f"{test}.c", "-o", obj])
            if r.returncode:
                raise SystemExit(r.stderr)
            sides = []
            for side in ("musl", "velc"):
                front = []
                if side == "musl" or a.mixed:
                    first, libc, last = [lib / "crt1.o", lib / "crti.o"], lib / "libc.a", [lib / "crtn.o"]
                    if side == "velc":
                        front = [a.objects / f"{u}.o" for u in mixed.split()]
                else:
                    first, libc, last = [a.crt], archive, []
                    if a.hooks:
                        front = [HERE / "hooks.c", "-Wl,--wrap=close,--wrap=setuid,--wrap=setgid,--wrap=setgroups"]
                place = work / side / test
                place.mkdir(parents=True)
                exe = place / test
                r = run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, *first, obj, *front,
                         "-Wl,--start-group", libc, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *last])
                if r.returncode:
                    sides.append(["link failed", *r.stderr.splitlines()])
                    continue
                command = [*prefix, exe] if prefix is not None else [
                    *NS, "bash", HERE / "resolver.sh", exe, HERE / "dns.py", place]
                try:
                    r = run(command, timeout=240, env={"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL": "C"})
                    lines = (r.stdout + r.stderr).splitlines() + [f"exit {r.returncode}"]
                except subprocess.TimeoutExpired as e:
                    lines = (e.stdout or b"").decode(errors="backslashreplace").splitlines() + ["timeout"]
                lines = [re.sub(r"/tmp/(gap|adm|aio)[A-Za-z0-9]{6}", "TMP", x.replace(str(place), "PLACE")) for x in lines]
                sides.append(lines)
            left, right = sides
            matcher = difflib.SequenceMatcher(None, left, right, autojunk=False)
            match = sum(b.size for b in matcher.get_matching_blocks())
            different = max(len(left), len(right)) - match
            delta = [d for d in difflib.unified_diff(left, right, "musl", "velc", lineterm="", n=0)]
            report[test] = {"match": match, "different": different, "exit": left[-1:], "delta": delta}
            print(f"{test}: match {match} different {different} (musl {left[-1]})", flush=True)
            for d in delta[:a.show]:
                print("   ", d[:300])
    total = collections.Counter()
    for r in report.values():
        total.update(match=r["match"], different=r["different"])
    print(f"{'mixed link, not a velc pass' if a.mixed else 'velc link with hooks.c' if a.hooks else 'full velc link'}: {dict(total)}")
    if a.out:
        a.out.write_text(json.dumps({"link": "mixed" if a.mixed else "hooks" if a.hooks else "full", "tests": report}, indent=1) + "\n")
    return bool(total["different"])


if __name__ == "__main__":
    raise SystemExit(main())
