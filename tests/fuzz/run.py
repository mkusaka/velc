#!/usr/bin/env python3
"""Build and run the differential fuzzers (README.md).

usage: run.py replay|fuzz|table|check [options] [TARGET...]
replay  every saved input with both kinds of guard page, with the shipped
        libc.a (--shipped) or with the instrumented units
fuzz    look for new inputs and differences for --seconds with each target
table   replay with source coverage and write the functions that were reached
        to docs/porting/checks/fuzz.tsv
check   the lists that need no compiler: exclusions, corpus, targets
"""
import argparse
import concurrent.futures as futures
import functools
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import struct
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ARCH = platform.machine()
TABLE = ROOT / "docs/porting/checks/fuzz.tsv"
# Target: instrumented units, the crates whose functions it is about, and whether
# it needs a namespace: resolver and accounts for their own /etc and network, wordexp because
# it starts a shell, which must not see other processes. The target loader is a
# dynamic program, whose libc.so is linked again with the instrumented unit. It
# runs on x86-64 only: velc checks a mapped file there. On AArch64 it trusts one,
# as musl does (crates/velc-ldso/README.md, E2), so no death of it is an error.
TARGETS = {
    "strtod": (["strtod"], ["strtod"], False),
    "fnmatch": (["wctype"], ["wctype"], False),
    "regex": (["regex"], ["regex"], False),
    "dns": (["net", "velc-net", "velc-c"], ["net_unit", "net"], False),
    "mo": (["velc-text", "velc-c", "pleval"], ["text", "pleval"], False),
    "cat": (["cat"], ["cat"], False),
    "iconv": (["iconv"], ["iconv"], False),
    "printf": (["stdio"], ["stdio"], False),
    "stream": (["stdio"], ["stdio"], False),
    "scanf": (["scan", "stdio"], ["scan", "stdio"], False),
    "tz": (["timezone", "civil"], ["timezone", "civil"], False),
    "tzif": (["timezone", "civil"], ["timezone", "civil"], False),
    "strptime": (["strptime"], ["strptime"], False),
    "glob": (["glob"], ["glob"], False),
    "wordexp": (["wordexp"], ["wordexp"], True),
    "loader": (["ldso"], ["ldso"], False),
    "accounts": (["accounts", "shadow", "mntent"], ["accounts", "shadow", "mntent"], True),
    "resolver": (["resolver", "netdb"], ["resolver", "netdb"], True),
}
HERE_TARGETS = [t for t in TARGETS if t != "loader" or ARCH == "x86_64"]
SANCOV = ["-Cpasses=sancov-module", "-Cllvm-args=-sanitizer-coverage-level=3 -sanitizer-coverage-inline-8bit-counters"
          " -sanitizer-coverage-pc-table -sanitizer-coverage-trace-compares"]
REGIONS = ["-Cinstrument-coverage"]


def run(command, **options):
    r = subprocess.run([str(c) for c in command], capture_output=True, text=True, errors="replace", **options)
    if r.returncode:
        raise SystemExit(f"{' '.join(str(c) for c in command)}\n{r.stdout}{r.stderr}")
    return r.stdout


def units():
    """Unit: source, crate name, edition and flags, as the release build has them."""
    if ARCH == "aarch64":
        sys.path[:0] = [str(ROOT / "tools/aarch64")]
        import build
        return {u: (source, crate, edition, build.FLAGS) for u, source, crate, edition in build.units(None)}
    sys.path[:0] = [str(ROOT / "tools"), str(ROOT / "verification")]
    import x86_objects
    common = [f for f in x86_objects.COMMON if not f.startswith(("--target", "--emit"))]
    return {u: (f"crates/velc-{crate}/src/{'lib' if crate == 'ffi' else 'standalone'}.rs", name,
                "2021" if crate == "ffi" else "2024", common + flags)
            for u, (crate, name, flags) in x86_objects.inventory(ROOT).items()}


class Build:
    def __init__(self, args):
        self.args, self.work = args, args.work.resolve()
        self.work.mkdir(parents=True, exist_ok=True)
        self.engine = self.work / "engine"
        run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-std=gnu11", HERE / "engine.c", "-o", self.engine])
        self.cc = ["gcc", "-std=gnu11", "-O2", "-g", "-fno-builtin", "-Wall", "-Werror", "-nostdinc", "-isystem", args.musl / "include"]
        if "loader" in args.targets:  # one object of the worker for both kinds of programs
            self.cc.append("-fPIC")
        # The headers of the kernel, behind those of musl.
        for path in ("/usr/include", f"/usr/include/{ARCH}-linux-gnu"):
            self.cc += ["-isystem", path]
        self.object("worker", HERE / "worker.c")
        self.object("hooks", HERE / "hooks.c")

    def archive(self):
        """velc as rustc alone builds it, for a machine where nobody ran the verifier (x86-64 only)."""
        lib = self.work / "lib"
        lib.mkdir(exist_ok=True)
        names = [u for u in units() if u != "ldso"]
        objects = self.instrumented(names, "plain", [], debug=False)
        run(["cc", "-c", ROOT / "crates/velc-boot/src/crt1.S", "-o", lib / "crt1.o"])
        run(["cc", "-c", ROOT / "crates/velc-boot/src/Scrt1_x86_64.S", "-o", lib / "Scrt1.o"])
        below = lib / "crates"
        shutil.rmtree(below, ignore_errors=True)
        below.mkdir()
        self.crates.objects(below, plain=True)
        (lib / "libvelc.a").unlink(missing_ok=True)
        run(["ar", "crsD", lib / "libvelc.a", *objects.values(), *sorted(below.glob("*.o"))])
        self.args.velc = lib

    def object(self, name, source):
        run([*self.cc, "-I", HERE, "-c", source, "-o", self.work / f"{name}.o"])

    def instrumented(self, names, kind, flags, debug=True):
        """Compile units of velc again, from the same source with the same cfg."""
        table = units()
        sys.path.insert(0, str(ROOT / "tools"))
        import crates
        self.crates = crates.made(ROOT, self.work / f"crates-{kind}", self.args.verus)
        imports = self.crates.imports("rustc")

        def one(unit):
            if unit in self.crates.uses:
                source, crate, edition = self.crates.source(unit), self.crates.name(unit), "2024"
                base = [f for f in self.crates.flags if f != "--edition=2024"]
                below = self.crates.imports("rustc", unit)
            else:
                source, crate, edition, base = table[unit]
                below = imports
            out = self.work / f"{unit}.{kind}.o"
            base = [f for f in base if f != "-Dwarnings"]
            run(["rustc", "--crate-name", crate, "--edition", edition, *base, "-Awarnings", *(["-g"] if debug else []), *flags, *below,
                 "--extern", f"vstd={self.args.verus}/libvstd.rlib", "-L", f"dependency={self.args.verus}",
                 "--emit=obj", "-o", out, source], cwd=ROOT)
            return out
        with futures.ThreadPoolExecutor(self.args.jobs) as pool:
            return dict(zip(names, pool.map(one, names)))

    def link(self, target, kind, objects):
        """One worker. Objects of units come before the archive and replace its members."""
        lib, exe = self.args.musl / "lib" if kind == "musl" else self.args.velc, self.work / f"{target}-{kind}"
        ends = [lib / "crti.o", lib / "crtn.o"] if kind == "musl" else []
        archive = next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())
        # Without optimisation of the counters some panics stay, which no input may reach.
        loose = ["-Wl,--unresolved-symbols=ignore-in-object-files"] if kind == "regions" else []
        run(["gcc", *loose, "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", *ends[:1], self.work / "worker.o", self.work / "hooks.o",
             self.work / f"{target}.t.o", *objects, "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1:]])
        return exe

    def dynamic(self, target, kind, objects, out):
        """A worker of the target loader, with the interpreter that it tests."""
        musl = kind == "musl"
        lib, exe = self.args.musl / "lib" if musl else self.args.velc, self.work / f"{target}-{kind}"
        library, hooks = lib / "libc.so", [self.work / "hooks.o"]
        if objects:
            library, script = self.work / "loader-libc.so", self.work / "private.map"
            script.write_text("{ local: _R*; _ZN*; };\n")
            archive = next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())
            run(["ld", "-shared", "-e", "_dlstart", f"--dynamic-list={ROOT}/crates/velc-ldso/src/dynamic.list", f"--version-script={script}",
                 "-soname", "libc.so", "-z", "now", "-z", "relro", "-z", "noexecstack", "--hash-style=both", "-o", library,
                 *objects, *hooks, "--whole-archive", archive])
            hooks = []
        ends = [lib / "crti.o", lib / "crtn.o"] if musl else []
        run(["gcc", "-pie", "-nostdlib", "-o", exe, lib / "Scrt1.o", *ends[:1], self.work / "worker.o", *hooks, self.work / f"{target}.t.o",
             library, "-lgcc", f"-Wl,--dynamic-linker={library}", *ends[1:]])
        out.mkdir(parents=True, exist_ok=True)
        for hash_style in ("gnu", "both"):
            run([*self.cc, "-shared", "-nostdlib", "-nostartfiles", ROOT / "tests/loader/damaged-lib.c", "-Wl,-z,relro,-z,now,-z,text,-z,noexecstack,-z,max-page-size=4096",
                 f"-Wl,--hash-style={hash_style}", "-o", out / f"{hash_style}.so"])
        return exe

    def pair(self, target, kind, objects, out):
        self.object(f"{target}.t", HERE / f"targets/{target}.c")
        if target == "loader":
            return self.dynamic(target, kind, objects, out), self.dynamic(target, "musl", [], out)
        return self.link(target, kind, objects), self.link(target, "musl", [])

    def start(self, mode, target, pair, out, seconds=0, files=()):
        out.mkdir(parents=True, exist_ok=True)
        apart = ["unshare", "-Urpfm", "--kill-child"] if TARGETS[target][2] else []
        r = subprocess.run([str(c) for c in (*apart, self.engine, mode, *pair, out, seconds, self.args.seed, self.args.limit, *files)],
                           capture_output=True, text=True, errors="replace")
        if r.returncode not in (0, 1):
            raise SystemExit(f"{target}: exit {r.returncode}\n{r.stdout}{r.stderr}")
        report = json.loads(r.stdout.splitlines()[-1])
        found = (out / "findings.txt").read_text()
        print(f"{target}: {report['executions']} executions in {report['seconds']} s, {report['reached']}/{report['edges']} edges"
              f" (from {report['reached_at_start']}), corpus {report['given']} -> {report['corpus']}, excluded {report['excluded']},"
              f" findings {report['findings']}", flush=True)
        if found:
            print("\n".join("  " + line[:400] for line in found.splitlines()[:60]), flush=True)
        return report


def saved(target):
    """The corpus that the fuzzer grows, and the inputs of errors that were found, which stay as they are."""
    return [p for p in (HERE / "corpus" / f"{target}.txt", HERE / "regress" / f"{target}.txt") if p.exists()]


# Source coverage: which functions were reached


def functions(obj):
    """MD5 of the symbol: (file, name) for the functions of an object, from its debug information."""
    folders, files = {}, {}
    table = ""
    for line in run(["readelf", "--debug-dump=line", obj]).splitlines():
        if "Table (offset" in line:
            table = line
        m = re.match(r"\s+(\d+)\s+(.*)$", line)
        if m and "Directory Table" in table:
            folders[int(m[1])] = m[2]
        m = re.match(r"\s+(\d+)\s+(\d+)\s+\d+\s+\d+\s+(.*)$", line)
        if m and "File Name Table" in table:
            files[int(m[1])] = f"{folders.get(int(m[2]), '')}/{m[3]}"
        if "Line Number Statements" in line:
            break
    found, entry = {}, {}

    def close():
        if entry.get("linkage_name") and entry.get("decl_file"):
            found[entry["linkage_name"]] = (files.get(int(entry["decl_file"]), ""), entry.get("name", ""))
    for line in run(["readelf", "--debug-dump=info", obj]).splitlines():
        if "Abbrev Number" in line:
            close()
            entry = {} if "DW_TAG_subprogram" in line else {"skip": 1}
        elif "skip" not in entry:
            m = re.match(r"\s*<[0-9a-f]+>\s+DW_AT_(\w+)\s*: (?:\(indirect string, offset: 0x[0-9a-f]+\): )?(.*)$", line)
            if m:
                entry[m[1]] = m[2].strip()
    close()
    names = list(found)
    pretty = run(["c++filt"], input="\n".join(names)).splitlines()
    result = {}
    for symbol, text in zip(names, pretty):
        file, own = found[symbol]
        file = os.path.normpath(file)
        if file.startswith("crates/"):
            key = int.from_bytes(hashlib.md5(symbol.encode()).digest()[:8], "little")
            name = exported(file, own) if text == symbol else short(text, file)
            # A closure of a static has no function around it.
            if not name.isupper():
                result[key] = (file, name)
    return result


@functools.cache
def modules(crate):
    return {m for p in (ROOT / "crates" / crate).rglob("*.rs") for m in re.findall(r"\bmod (\w+)", p.read_text())}


@functools.cache
def inline(file):
    """The modules that a file has inside; the ledger names them, but not those that are files."""
    return set(re.findall(r"^ *(?:pub(?:\(\w+\))? )?mod (\w+) *\{", (ROOT / file).read_text(), re.M))


def exported(file, name):
    """A function with a C name; its symbol does not say that it is a method."""
    owner = ""
    for line in (ROOT / file).read_text().splitlines():
        if re.match(r"\S", line):
            m = re.match(r"(?:unsafe )?impl(?:<[^>]*>)? (\w+)[^ ]* \{", line)
            owner = m[1] + "::" if m else ""
        elif owner and re.search(rf"\bfn {name}\b", line):
            return owner + name
    return name


def short(text, file):
    """velc_a::b::<impl c::D for e::F>::g::{closure#0} as the ledger writes it."""
    text = re.sub(r"::\{closure.*$", "", text)

    def last(path):
        depth, cut = 0, 0
        for i, c in enumerate(path):
            depth += (c == "<") - (c == ">")
            if depth == 0 and path.startswith("::", i) and path[i + 2:i + 3] != "<":
                cut = i + 2
        return re.sub(r"(::)?<.*$", "", path[cut:])
    if not text.startswith("<"):
        # Functions around it belong to the name, crate and modules do not.
        if "<" in text:
            return last(text)
        crate, *outer, name = text.split("::")
        inside = (modules(crate.replace("_", "-", 1)) | modules(file.split("/")[1])) - inline(file)
        return "::".join([p for p in outer if p not in inside] + [name])
    depth = 0
    for end, c in enumerate(text):
        depth += (c == "<") - (c == ">")
        if not depth:
            break
    inner, method = text[1:end], last(text[end + 1:])
    if " as " in inner:
        a, b = inner.split(" as ", 1)
        return f"<{'&' * a.startswith('&')}{last(a)} as {last(b)}>::{method}"
    around = [p for p in inner.split("<")[0].split("::")[1:-1] if p in inline(file)]
    return "::".join([*around, last(inner), method])


def regions(exe, counters, names):
    """(file, function): counters that are not zero, all counters."""
    blob = exe.read_bytes()
    section = {}
    for line in run(["readelf", "-SW", exe]).splitlines():
        m = re.match(r"\s*\[\s*\d+\]\s+(__llvm_prf_\w+)\s+\w+\s+([0-9a-f]+)\s+([0-9a-f]+)\s+([0-9a-f]+)", line)
        if m:
            section[m[1]] = tuple(int(x, 16) for x in m.groups()[1:])
    address, offset, size = section["__llvm_prf_data"]
    base = section["__llvm_prf_cnts"][0]
    # LLVM 23: name, hash, relative counters, ..., number of counters at 56
    record, count_at = 72, 56
    result = {}
    for at in range(0, size, record):
        name, _, relative = struct.unpack_from("<QQq", blob, offset + at)
        count = struct.unpack_from("<I", blob, offset + at + count_at)[0]
        start = address + at + relative - base
        if start < 0 or start + 8 * count > len(counters):
            raise SystemExit("the layout of the coverage records is not known")
        hit = sum(1 for (c,) in struct.iter_unpack("<Q", counters[start:start + 8 * count]) if c)
        if name in names:
            old = result.get(names[name], (0, 0))
            result[names[name]] = (max(old[0], hit), max(old[1], count))
    return result


def write_table(target, result, crates):
    """Replace what the table says about this target on this architecture."""
    head = "place\ttool\tcheck\tresult\tnote"
    lines = TABLE.read_text().splitlines()[1:] if TABLE.exists() else []
    rows = {}
    for line in lines:
        place, _, check, verdict, note = line.split("\t")
        parts = dict(p.split(" ", 1) for p in note.split("; "))
        if check == f"tests/fuzz {target}":
            parts.pop(ARCH, None)
        if parts:
            rows[place, check] = verdict, parts
    for (file, name), (hit, count) in result.items():
        if hit and file.split("/")[1] in {f"velc-{c}" for c in crates}:
            rows.setdefault((f"{file}:{name}", f"tests/fuzz {target}"), ("ok", {}))[1][ARCH] = f"{hit}/{count} regions"
    TABLE.parent.mkdir(parents=True, exist_ok=True)
    TABLE.write_text("\n".join([head, *("\t".join([place, "fuzz", check, verdict, "; ".join(f"{a} {t}" for a, t in sorted(parts.items()))])
                                        for (place, check), (verdict, parts) in sorted(rows.items()))]) + "\n")


def check():
    """What can be wrong without a compiler."""
    wrong = []
    listed = [line.split("\t") for line in (HERE / "exclusions.tsv").read_text().splitlines()[1:]]
    names = {row[0]: row[1] for row in listed}
    used = {}
    for target in TARGETS:
        source = (HERE / f"targets/{target}.c").read_text()
        for how, name in re.findall(r'\b(uncompared|undefined|endless|instead)\("([^"]*)"', source):
            used[name] = how
        if not saved(target):
            wrong.append(f"{target}: no corpus")
    for path in sorted((HERE / "targets").glob("*.c")):
        if path.stem not in TARGETS:
            wrong.append(f"{path.name}: no target of run.py")
    wrong += [f"exclusions.tsv: {n}: the targets do not use it as {names.get(n)}" for n in names if used.get(n) != names[n]]
    wrong += [f"exclusions.tsv: {n} is missing" for n in used if n not in names]
    wrong += [f"exclusions.tsv: {row[0]}: no reason" for row in listed if len(row) != 4 or not all(row)]
    size = sum(p.stat().st_size for d in ("corpus", "regress") for p in (HERE / d).glob("*"))
    if size > 600_000:
        wrong.append(f"the corpus has {size} bytes")
    print("\n".join(wrong) if wrong else f"{len(TARGETS)} targets, {len(names)} exclusions, {size} bytes of saved inputs")
    return bool(wrong)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["replay", "fuzz", "table", "check"])
    parser.add_argument("targets", nargs="*", metavar="TARGET")
    parser.add_argument("--musl", type=pathlib.Path, help="musl install prefix")
    parser.add_argument("--velc", type=pathlib.Path, help="directory with crt1.o and libc.a or libvelc.a; without it velc is built, but not verified (x86-64 only)")
    parser.add_argument("--verus", type=pathlib.Path, help="directory with libvstd.rlib")
    parser.add_argument("--work", type=pathlib.Path, help="directory for objects and results")
    parser.add_argument("--shipped", action="store_true", help="replay: use only the shipped archive")
    parser.add_argument("--seconds", type=float, default=10)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--limit", type=int, default=1000, help="milliseconds for one input")
    parser.add_argument("--jobs", type=int, default=2, help="compilers at once")
    parser.add_argument("--results", type=pathlib.Path, help="fuzz: put findings and new corpora there as well")
    parser.add_argument("--save", action="store_true", help="fuzz: put the new corpus into the tree")
    args = parser.parse_args()
    if args.command == "check":
        return check()
    chosen = args.targets or HERE_TARGETS
    if set(chosen) - set(HERE_TARGETS):
        parser.error(f"targets on {ARCH} are {' '.join(HERE_TARGETS)}")
    for name in ("musl", "work") + (() if args.shipped else ("verus",)):
        if not getattr(args, name):
            parser.error(f"--{name} is missing")
    if not args.velc and (args.shipped or ARCH != "x86_64"):
        parser.error("--velc is missing")
    for name in ("musl", "velc", "verus", "work", "results"):
        if getattr(args, name):
            setattr(args, name, getattr(args, name).resolve())
    args.targets = chosen
    build = Build(args)
    if not args.velc:
        build.archive()
    kind, flags = {"table": ("regions", REGIONS)}.get(args.command, ("edges", SANCOV))
    needed = [] if args.shipped else sorted({u for t in chosen for u in TARGETS[t][0]})
    objects = build.instrumented(needed, kind, flags)
    reports = {}
    for target in chosen:
        out = args.work / "out" / target
        pair = build.pair(target, "shipped" if args.shipped else kind, [] if args.shipped else [objects[u] for u in TARGETS[target][0]], out)
        report = reports[target] = build.start("fuzz" if args.command == "fuzz" else "replay", target, pair, out, args.seconds, saved(target))
        if args.command == "table":
            if report["restarts"]:
                raise SystemExit(f"{target}: velc restarted and its counters are lost")
            if report["musl_interruptions"]:
                raise SystemExit(f"{target}: unexpected musl interruption")
            names = {}
            for unit in TARGETS[target][0]:
                names.update(functions(objects[unit]))
            result = regions(pair[0], (out / "counters").read_bytes(), names)
            inside = {k: v for k, v in result.items() if k[0].split("/")[1] in {f"velc-{c}" for c in TARGETS[target][1]}}
            report["functions"] = [sum(1 for h, _ in inside.values() if h), len(inside)]
            report["regions"] = [sum(h for h, _ in inside.values()), sum(n for _, n in inside.values())]
            report["not reached"] = sorted(f"{f}:{n}" for (f, n), (h, _) in inside.items() if not h)
            print(f"  functions {report['functions']}, regions {report['regions']}; not reached: {' '.join(report['not reached'])}")
            write_table(target, result, TARGETS[target][1])
        if args.results:
            args.results.mkdir(parents=True, exist_ok=True)
            for name in ("findings", "corpus", "slowest"):
                if (out / f"{name}.txt").exists() and (out / f"{name}.txt").stat().st_size:
                    (args.results / f"{target}-{name}.txt").write_bytes((out / f"{name}.txt").read_bytes())
        if args.save and args.command == "fuzz":
            (HERE / "corpus").mkdir(exist_ok=True)
            (HERE / "corpus" / f"{target}.txt").write_text((out / "corpus.txt").read_text())
    (args.work / f"{args.command}.json").write_text(json.dumps(reports, indent=1) + "\n")
    bad = [t for t, r in reports.items() if r["findings"]]
    print(f"findings in {' '.join(bad)}" if bad else f"{len(reports)} targets without findings")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
