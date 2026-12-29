#!/usr/bin/env python3
"""Compare locale names, locale files and message catalogues with musl.

Each program is one object compiled against the musl headers. "static" links
it with each libc.a; "dynamic" runs one ELF, linked with musl, under both
interpreters. "exhausted" replaces the allocator inside the library, which
only a static link can. All catalogues are made here in a private directory.
"""
import argparse
import concurrent.futures as futures
import difflib
import json
import pathlib
import platform
import struct
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent


def mo(messages, order="<", plural=None):
    """A GNU MO file. Keys and values may contain NUL for plural forms."""
    header = "Content-Type: text/plain; charset=UTF-8\n" + (f"Plural-Forms: {plural}\n" if plural else "")
    pairs = sorted((k.encode(), v.encode()) for k, v in {"": header, **messages}.items())
    n, at = len(pairs), 28 + 16 * len(pairs)
    tables, blob = [b"", b""], b""
    for side in (0, 1):
        for pair in pairs:
            tables[side] += struct.pack(order + "II", len(pair[side]), at + len(blob))
            blob += pair[side] + b"\0"
    return struct.pack(order + "7I", 0x950412DE, 0, n, 28, 28 + 8 * n, 0, 0) + b"".join(tables) + blob


GERMAN = {
    "No such file or directory": "Datei oder Verzeichnis nicht gefunden", "Invalid argument": "Ungültiges Argument",
    "No error information": "Keine Fehlerinformation", "Segmentation fault": "Speicherzugriffsfehler",
    "Unknown signal": "Unbekanntes Signal", "Name does not resolve": "Name nicht auflösbar", "Host not found": "Rechner unbekannt",
    "Unknown error": "Unbekannter Fehler", "No match": "Kein Treffer", ": unrecognized option: ": ": unbekannte Option: ",
    ": option requires an argument: ": ": Option braucht ein Argument: ", ": option is ambiguous: ": ": Option ist mehrdeutig: ",
    ": option does not take an argument: ": ": Option ohne Argument: ", "May": "Mai", "Thu": "Do", "Thursday": "Donnerstag",
    "PM": "nachm", "%m/%d/%y": "%d.%m.%Y", "%a %b %e %T %Y": "%A, %e. %B %Y, %X", "%I:%M:%S %p": "",
    "^[yY]": "^[jJyY]", "yes": "ja", "no": "nein", "%H:%M:%S": "%H.%M.%S",
}
PLURALS = "one\0many"


def locale_files(root):
    first, second = root / "first", root / "second"
    first.mkdir()
    second.mkdir()
    (first / "de_DE").write_bytes(mo(GERMAN))
    (second / "de_DE").write_bytes(mo({"yes": "wrong directory"}))
    (second / "two").write_bytes(mo({"yes": "second", "May": "M" * 99, "%m/%d/%y": "%c%c%c%c%c",
                                    "%H:%M:%S": "T" * 99}))
    (second / "swapped").write_bytes(mo(GERMAN, ">"))
    (second / "broken").write_bytes(mo(GERMAN)[:60])
    (second / "empty").write_bytes(b"")
    return f"/nonexistent:{first}::{'x' * 300}:{second}"


def catalogues(root):
    def add(locale, category, text, **more):
        path = root / "text" / locale / category
        path.mkdir(parents=True, exist_ok=True)
        (path / "app.mo").write_bytes(mo({"hello": text, PLURALS: f"{text} 0\0{text} 1\0{text} 2"}, **more))
    three = "nplurals=3; plural=n==1 ? 0 : n>=2 && n<=4 ? 1 : 2;"
    add("de_DE", "LC_MESSAGES", "hallo", plural="nplurals=2; plural=n != 1;")
    add("de", "LC_MESSAGES", "hallo de")
    add("de@euro", "LC_MESSAGES", "hallo euro", plural=three)
    add("de_CH", "LC_MESSAGES", "gruezi", order=">")
    add("sr", "LC_MESSAGES", "zdravo", plural=three)
    add("C", "LC_CTYPE", "ctype")
    add("C", "LC_MESSAGES", "c messages")
    add("de_DE", "LC_TIME", "zeit")
    return root / "text"


# Leave the public alias alone. The fixture calls it when memory is available.
WRAPPED = {"exhausted": {"musl": ["-Wl,--wrap=__libc_malloc", "-u", "__libc_malloc"],
                         "velc": ["-Wl,--defsym=__velc_malloc=locale_allocate"]}}
ENVIRONMENTS = {
    "empty": {}, "lang": {"LANG": "de_DE"}, "lang-c": {"LANG": "C"}, "all": {"LC_ALL": "fr_FR.UTF-8", "LANG": "de_DE"},
    "all-first": {"LC_ALL": "fr_FR", "LC_TIME": "sv", "LANG": "de_DE"}, "all-empty": {"LC_ALL": "", "LC_TIME": "sv", "LANG": "de_DE"},
    "all-invalid": {"LC_ALL": "a/b", "LC_TIME": "sv", "LANG": "de_DE"},
    "mixed": {"LANG": "de_DE", "LC_TIME": "sv", "LC_MESSAGES": "", "LC_CTYPE": "C"},
    "invalid": {"LANG": "../etc/passwd", "LC_NUMERIC": ".hidden", "LC_COLLATE": "a" * 24},
    "path": {"LANG": "de_DE", "MUSL_LOCPATH": None}, "path-two": {"LC_ALL": "two", "MUSL_LOCPATH": None},
    "path-missing": {"LANG": "de_DE", "MUSL_LOCPATH": "/nonexistent"}, "path-empty": {"LANG": "de_DE", "MUSL_LOCPATH": ""},
}


def run(argv, **kw):
    return subprocess.run([str(a) for a in argv], capture_output=True, stdin=subprocess.DEVNULL, **kw)


def build(work, musl, velc, name):
    obj, lib, programs = work / f"{name}.o", musl / "lib", {}
    commands = [["gcc", "-std=gnu11", "-O1", "-fno-builtin", "-fPIC", "-w", "-nostdinc", "-isystem", musl / "include",
                 "-c", HERE / f"{name}.c", "-o", obj]]
    for side, first, last in (("musl", [lib / "crt1.o", lib / "crti.o"], [lib / "crtn.o"]), ("velc", [velc / "crt1.o"], [])):
        libc = lib / "libc.a" if side == "musl" else next(p for p in (velc / "libc.a", velc / "libvelc.a") if p.exists())
        programs["static", side] = work / f"{name}-static-{side}"
        commands.append(["gcc", "-static", "-no-pie", "-nostdlib", "-o", programs["static", side], *first, obj,
                         *WRAPPED.get(name, {}).get(side, []),
                         "-Wl,--start-group", libc, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *last])
        if name not in WRAPPED:
            # The same bytes run under both interpreters, chosen by argument.
            programs["dynamic", side] = work / f"{name}-dynamic"
    if name not in WRAPPED:
        commands.append(["gcc", "-pie", "-nostdlib", "-o", work / f"{name}-dynamic", lib / "Scrt1.o", lib / "crti.o", obj,
                         lib / "libc.so", "-lgcc", lib / "crtn.o"])
    for command in commands:
        done = run(command)
        if done.returncode:
            raise SystemExit(done.stderr.decode())
    return programs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py, or target/velc")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--out", type=pathlib.Path)
    p.add_argument("--show", type=int, default=10)
    a = p.parse_args()
    if platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("native aarch64 or x86-64 required")
    with tempfile.TemporaryDirectory(prefix="velc-locale-") as work:
        work = pathlib.Path(work)
        path, text = locale_files(work), catalogues(work)
        programs = {n: build(work, a.musl, a.velc, n) for n in ("names", "messages", "exhausted", "translated")}

        control = run([programs["exhausted"]["static", "velc"], text, "control"], env={"MUSL_LOCPATH": path}, timeout=60)
        if control.returncode != 77 or b"files 1 0" not in control.stdout:
            raise SystemExit(f"without failure the locale file must stay mapped: {control.returncode} {control.stdout[:200]!r}")
        print("exhausted without allocation failure: file retained, exit 77")

        def once(key):
            name, mode, side, env = key
            values = {k: path if v is None else v for k, v in ENVIRONMENTS[env].items()}
            loader = [] if mode == "static" else [(a.musl / "lib" if side == "musl" else a.velc) / "libc.so"]
            done = run([*loader, programs[name][mode, side], text], env=values, timeout=60)
            return [*done.stdout.splitlines(), *done.stderr.splitlines(), b"exit %d" % done.returncode]

        keys = [(n, m, s, e) for n in programs for m in ("static", "dynamic") for e in ENVIRONMENTS for s in ("musl", "velc")
                if (m, s) in programs[n]]
        with futures.ThreadPoolExecutor(a.jobs) as pool:
            got = dict(zip(keys, pool.map(once, keys)))
    report, bad = {}, 0
    for name, mode, side, env in keys:
        if side == "velc":
            continue
        left, right = got[name, mode, "musl", env], got[name, mode, "velc", env]
        if left[-1] != b"exit 0":
            raise SystemExit(f"{name} {mode} {env}: the reference failed: {left[-1].decode()}")
        delta = [d for d in difflib.diff_bytes(difflib.unified_diff, left, right, b"musl", b"velc", lineterm=b"", n=0)]
        bad += left != right
        report[f"{name} {mode} {env}"] = {"lines": len(left), "same": left == right}
        print(f"{name} {mode} {env}: {len(left)} lines {'same' if left == right else 'DIFFERENT'}")
        for d in delta[:a.show]:
            print("   ", d.decode(errors="backslashreplace")[:300])
    print(f"{len(report) - bad}/{len(report)} runs same, {sum(r['lines'] for r in report.values())} lines compared")
    if a.out:
        a.out.write_text(json.dumps(report, indent=1) + "\n")
    return bool(bad)


if __name__ == "__main__":
    raise SystemExit(main())
