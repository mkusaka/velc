#!/usr/bin/env python3
"""Compare the DNS parsers of velc and the pinned musl on malformed messages.

One case of `packets` is one message in memory that ends at a page without
access; the results, errno, the outputs with the bytes around them and the
state of the handle must be equal. One case of `answers` is one name that a
name server on the loopback device of a private network namespace answers with
a damaged message; both libraries get the same answers. No packet leaves the
namespace. The same object is linked against each library.
"""
import argparse
import json
import pathlib
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
NAMESPACE = ["unshare", "-Urnm", "--propagation", "private", "sh", "-c",
             "ip link set lo up && mount -t tmpfs etc /etc && : > /etc/hosts &&"
             " printf 'nameserver 127.0.0.1\\noptions timeout:1 attempts:1\\n' > /etc/resolv.conf && exec \"$@\"", "sh"]


def run(command, **options):
    return subprocess.run([str(c) for c in command], capture_output=True, text=True,
                          errors="backslashreplace", stdin=subprocess.DEVNULL, **options)


def side(work, name, lib, test, arguments, prefix):
    exe = work / f"{test}-{name}"
    ends = [lib / "crti.o", lib / "crtn.o"] if name == "musl" else []
    r = run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", *ends[:1], work / f"{test}.o",
             "-Wl,--start-group", lib / "libc.a", "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1:]])
    if r.returncode:
        raise SystemExit(r.stderr)
    r = run([*prefix, exe, *arguments], timeout=600, env={"PATH": "/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL": "C"})
    return [*r.stdout.splitlines(), *r.stderr.splitlines(), f"exit {r.returncode}"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    parser.add_argument("--answers", type=int, default=6000, help="number of names")
    parser.add_argument("--out", type=pathlib.Path)
    parser.add_argument("only", nargs="*", help="packets or answers")
    args = parser.parse_args()
    if unknown := set(args.only) - {"packets", "answers"}:
        raise SystemExit(f"no such tests: {sorted(unknown)}")
    report = {}
    with tempfile.TemporaryDirectory(prefix="dns-") as scratch:
        work = pathlib.Path(scratch)
        for test, arguments, prefix in (("packets", [], []), ("answers", [args.answers], NAMESPACE)):
            if test not in (args.only or [test]):
                continue
            r = run(["gcc", "-std=gnu11", "-O1", "-fno-builtin", "-w", "-nostdinc", "-isystem", args.musl / "include",
                     "-c", HERE / f"{test}.c", "-o", work / f"{test}.o"])
            if r.returncode:
                raise SystemExit(r.stderr)
            musl, velc = (side(work, n, lib, test, arguments, prefix)
                          for n, lib in (("musl", args.musl / "lib"), ("velc", args.velc)))
            # Reads behind a buffer: musl has them, velc must not.
            outside = {n: [x for x in lines if x.startswith("outside ")] for n, lines in (("musl", musl), ("velc", velc))}
            musl, velc = ([x for x in lines if not x.startswith("outside ")] for lines in (musl, velc))
            wrong = [(a, b) for a, b in zip(musl, velc) if a != b]
            if test == "answers" and outside["velc"] != ["outside 0"]:
                wrong.append((f"{outside['musl']}", f"{outside['velc']}, expected none"))
            complete = musl[-1] == "exit 0" and len(musl) > 100
            report[test] = {"records": len(musl), "different": len(wrong) + abs(len(musl) - len(velc)),
                            "complete": complete, "first": wrong[:5], "last": musl[-2]}
    if args.out:
        args.out.write_text(json.dumps(report, indent=1) + "\n")
    bad = {t: r for t, r in report.items() if r["different"] or not r["complete"]}
    for test, r in bad.items():
        print(f"{test}: complete {r['complete']}, {r['different']} records differ")
        for a, b in r["first"]:
            print(f"  musl {a[:300]}\n  velc {b[:300]}")
    print("; ".join(f"{t}: {r['records']} records, {r['different']} differ ({r['last'][:60]})" for t, r in report.items()))
    return bool(bad)


if __name__ == "__main__":
    raise SystemExit(main())
