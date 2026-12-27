#!/usr/bin/env python3
"""Check that a static program can replace each library function on its own.

A linker loads whole archive members. When a program defines a name itself and
uses all others, it gets two definitions if one of them loads the member of
this name, unless the library's one is weak. A name that a program can replace
with musl must be replaceable with velc too. The rule is computed from the
symbol tables, and real links of a sample confirm it in both directions.
Nothing is executed.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import platform
import re
import subprocess
import tempfile


# The loop of scalbnl is in scalblnl on x86-64. Both are functions of ISO C, which a program may not define.
JOINED = {"scalblnl"}
NOTE = {"aarch64": b'.section .note.GNU-stack,"",%progbits\n', "x86_64": b'.section .note.GNU-stack,"",@progbits\n'}


class Archive:
    def __init__(self, path):
        text = subprocess.run(["nm", "-g", path], capture_output=True, text=True, check=True).stdout
        self.functions, self.needs, self.home = [], [], {}
        for part in text.split("\n\n"):
            rows = re.findall(r"^[0-9a-f]* *([A-Za-z]) (\S+)$", part, re.M)
            # {function: whether the definition is strong} and the undefined names of each member
            self.functions.append({name: kind == "T" for kind, name in rows if kind in "TW"})
            self.needs.append([name for kind, name in rows if kind == "U"])
            for kind, name in rows:
                if kind not in "Uwv":
                    self.home.setdefault(name, len(self.needs) - 1)

    def names(self):
        return {n for part in self.functions for n in part if not n.startswith("__")}

    def clash(self, own, names):
        """Why a program with its own OWN that uses all NAMES has two definitions of it, or nothing."""
        home = self.home.get(own)
        if home is None or not self.functions[home].get(own):
            return []
        seen, todo = set(), [n for n in names if n != own]
        for name in todo:
            at = self.home.get(name)
            if at is None or at in seen or name == own:
                continue
            if at == home:
                return sorted((self.functions[home].keys() & names) - {own}) or [name]
            seen.add(at)
            todo += self.needs[at]
        return []


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    p.add_argument("--jobs", type=int, default=6)
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    note = NOTE[platform.machine()]
    sides = {"musl": a.musl / "lib", "velc": a.velc}
    archives = {side: next(q for q in (lib / "libc.a", lib / "libvelc.a") if q.exists()) for side, lib in sides.items()}
    libraries = {side: Archive(archive) for side, archive in archives.items()}
    names = sorted(libraries["musl"].names() & libraries["velc"].names() - {"_start", "_init", "_fini"})
    predicted = {(side, n): library.clash(n, set(names)) for side, library in libraries.items() for n in names}
    gcc = subprocess.run(["gcc", "-print-libgcc-file-name"], capture_output=True, text=True, check=True).stdout.strip()
    with tempfile.TemporaryDirectory(prefix="velc-archive-") as work:
        work = pathlib.Path(work)
        (work / "all").write_text("".join(f"-u {n}\n" for n in names))
        subprocess.run(["as", "-o", work / "main.o"], input=b".globl main\nmain: ret\n" + note, check=True)

        def replace(name):
            own = work / f"{name}.o"
            subprocess.run(["as", "-o", own], input=f".globl {name}\n{name}: ret\n".encode() + note, check=True)
            row = {}
            for side, lib in sides.items():
                done = subprocess.run(["ld", "-static", "-o", "/dev/null", lib / "crt1.o", work / "main.o", own,
                                       f"@{work / 'all'}", "--start-group", archives[side], gcc, "--end-group"],
                                      capture_output=True, text=True)
                row[side] = sorted(set(re.findall(r"multiple definition of `([^']+)'", done.stderr))) or (
                    ["error: " + done.stderr[-300:]] if done.returncode else [])
            return name, row
        base = replace("velc_unrelated_name")[1]
        if any(base.values()):
            raise SystemExit(f"the unmodified archives do not link: {base}")
        shared = [n for n in names if predicted["velc", n]]
        sample = sorted({*names[::len(names) // 60 + 1], *shared[::len(shared) // 20 + 1], "malloc", "fnmatch", "open"})
        with futures.ThreadPoolExecutor(a.jobs) as pool:
            linked = dict(pool.map(replace, sample))
    wrong = [(n, side) for n, row in linked.items() for side in sides if bool(row[side]) != bool(predicted[side, n])]
    worse = {n: predicted["velc", n] for n in names if predicted["velc", n] and not predicted["musl", n] and n not in JOINED}
    free = sum(not predicted["musl", n] for n in names)
    print(f"{len(names)} functions: {free} replaceable with musl, of these {len(worse)} not with velc; "
          f"{len(sample)} sampled links, {len(wrong)} against the prediction")
    for name, why in worse.items():
        print("   ", name, "shares a member with", *why[:6])
    for name, side in wrong:
        print("   ", name, side, "predicted", predicted[side, name], "linked", linked[name][side])
    if a.out:
        a.out.write_text(json.dumps({"names": len(names), "worse": worse, "links": linked}, indent=1) + "\n")
    return bool(worse or wrong)


if __name__ == "__main__":
    raise SystemExit(main())
