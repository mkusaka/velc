#!/usr/bin/env python3
"""Compare float/double math and <fenv.h> with musl, bit for bit.

probe.c is compiled once. The same object is linked against musl's libc.a and
again with the component objects placed first. The linker map decides which
archive or object supplied each tested symbol. A call matches when its result
bits, stored outputs and FPSR exception bits are all equal; every difference is
counted, including one-ulp and NaN-payload differences.
"""
import argparse
import collections
import concurrent.futures as futures
import json
import pathlib
import platform
import re
import struct
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
UNITS = """core velc_c velc_bytes velc_math
erf cpow exp10 gamma cexp velc_os velc_lock lgammar
bessel0 besseln""".split()
RECORD = struct.Struct("<2Q4QqII")
MODES = ("nearest", "upward", "downward", "tozero")
# Tests that exercise symbols other than their own name.
SYMBOLS = {
    "creal": ["creal", "cimag"], "crealf": ["crealf", "cimagf"], "nan": ["nan", "nanf"],
    "rand48": "drand48 erand48 lrand48 nrand48 mrand48 jrand48 srand48 seed48 lcong48".split(),
    "rand": ["rand", "srand", "rand_r"],
    "fenv": """feclearexcept feraiseexcept fetestexcept fegetround fesetround fegetenv
        fesetenv feholdexcept feupdateenv fegetexceptflag fesetexceptflag __flt_rounds""".split(),
}


def run(*command, providers=None, **options):
    done = subprocess.run(list(map(str, command)), text=True, capture_output=True, **options)
    if done.returncode:
        if providers is not None:
            subprocess.run([sys.executable, HERE.parents[1] / "partial.py", providers], input=done.stderr, text=True)
            raise SystemExit(f"{command[0]} failed ({done.returncode})")
        raise SystemExit(f"{command[0]} failed ({done.returncode}):\n{done.stderr}")
    return done.stdout


def addresses(program):
    rows = (l.split() for l in run("nm", program).splitlines())
    return {r[-1]: int(r[0], 16) for r in rows if len(r) == 3}


def owners(program, mapfile):
    """Map each function to the input file whose section contains it."""
    ranges = []
    # A long section name puts its address on the following map line.
    text = re.sub(r"\n\s+(0x[0-9a-f]+\s+0x[0-9a-f]+ )", r" \1", mapfile.read_text())
    for m in re.finditer(r"^ \.text\S*\s+(0x[0-9a-f]+)\s+(0x[0-9a-f]+) (\S.*)$", text, re.M):
        start, size = int(m[1], 16), int(m[2], 16)
        if start and size:
            ranges.append((start, start + size, m[3]))
    found = {}
    for name, address in addresses(program).items():
        for low, high, source in ranges:
            if low <= address < high:
                found[name] = source
    return found


def ulps(a, b, single):
    bits = 32 if single else 64
    top = 1 << (bits - 1)
    a, b = (top - x if x >= top else x for x in (a, b))
    return abs(a - b)


def compare(job):
    name, programs, count, seed = job
    data = []
    for program in programs:
        p = subprocess.run([program, name, str(count), str(seed)], capture_output=True, timeout=300)
        if p.returncode:
            raise SystemExit(f"{program} {name}: exit {p.returncode}")
        data.append(p.stdout)
    want, got = data
    assert len(want) == len(got) and want, name
    total = len(want) // RECORD.size
    kinds, samples, worst = collections.Counter(), [], 0
    if want != got:
        single = (name.endswith("f") and name != "erf") or name in ("lgammaf_r",)
        nanbits = 0x7f800000 if single else 0x7ff0000000000000
        full = 0x7fffffff if single else 0x7fffffffffffffff
        for i in range(total):
            low = i * RECORD.size
            a, b = want[low:low + RECORD.size], got[low:low + RECORD.size]
            if a == b:
                continue
            a, b = RECORD.unpack(a), RECORD.unpack(b)
            kind = []
            if a[:2] != b[:2]:
                pairs = [(x, y) for x, y in zip(a[:2], b[:2]) if x != y]
                if all(x & full > nanbits and y & full > nanbits for x, y in pairs):
                    kind.append("nan-payload")
                elif any(x & full > nanbits or y & full > nanbits for x, y in pairs):
                    kind.append("nan-vs-number")
                else:
                    kind.append("value")
                    worst = max([worst] + [ulps(x, y, single) for x, y in pairs])
            if a[2:7] != b[2:7]:
                kind.append("output")
            if a[7] != b[7]:
                kind.append("flags")
            kinds["+".join(kind)] += 1
            if len(samples) < 6 or (kinds["+".join(kind)] <= 2 and len(samples) < 20):
                samples.append({
                    "mode": MODES[i * 4 // total], "kind": "+".join(kind),
                    "in": [hex(v) for v in a[2:6]],
                    "musl": [hex(v) for v in a[:2]] + [a[6], hex(a[7])],
                    "velc": [hex(v) for v in b[:2]] + [b[6], hex(b[7])]})
    return name, total, dict(kinds), worst, samples


def check_fused_sub(out):
    source = HERE.parents[2] / "crates/velc-base/src/arch/fp.rs"
    # Without the helpers that carry contracts: those need the verifier's crates, and the probe calls none.
    body = re.sub(r"^verus! \{\n.*?^\}\n\}\n", "", source.read_text().replace("use vstd::prelude::*;\n", ""), flags=re.M | re.S)
    opcode = 'asm!("fnmsub '
    if body.count(opcode) != 1:
        raise SystemExit("stale FNMSUB control")
    probe = out / "fused_sub.rs"
    probe.write_bytes((HERE / "fused_sub.rs").read_bytes())
    for tag, text in (("right", body), ("wrong", body.replace(opcode, 'asm!("fmsub '))):
        (out / "fp.rs").write_text(text)
        exe = out / f"fused-sub-{tag}"
        run("rustc", "--edition=2024", "-O", probe, "-o", exe)
        if tag == "right":
            print(run(exe, timeout=30).strip())
        else:
            wrong = subprocess.run([exe], capture_output=True, text=True, timeout=30)
            if not wrong.returncode or "FNMSUB scalar result or flags" not in wrong.stderr:
                raise SystemExit("FMSUB was not rejected by the FNMSUB comparison")
            print("Wrong FMSUB rejected at the scalar comparison")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--objects", type=pathlib.Path, required=True)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--random", type=int, default=12000, help="random cases per mode")
    parser.add_argument("--seed", default="0x76656c63")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    if platform.machine() != "aarch64" or platform.system() != "Linux":
        raise SystemExit("this comparison requires native Linux aarch64")
    out = args.out
    out.mkdir(parents=True, exist_ok=True)
    check_fused_sub(out)
    gcc = ["gcc", "-specs", args.musl / "lib/musl-gcc.specs"]
    probe = out / "probe.o"
    run(*gcc, "-std=gnu11", "-O2", "-fno-builtin", "-frounding-math", "-ffp-contract=off",
        "-Wall", "-Werror", "-c", HERE / "probe.c", "-o", probe)
    # musl brings its own errno entries before section GC discards unrelated C wrappers.
    entries = out / "math_entries.o"
    run("objcopy", "--localize-symbol=__errno_location", "--localize-symbol=__h_errno_location",
        args.objects / "velc_c.o", entries)
    objects = [entries if u == "velc_c" else args.objects / f"{u}.o" for u in UNITS]
    programs = []
    for tag, extra in (("musl", []), ("velc", objects)):
        program = out / f"probe-{tag}"
        # Discard unrelated C entries (including thread hooks) and their dependencies.
        # The map below still checks the actual provider of every probed symbol.
        run(*gcc, "-static", "-Wl,--gc-sections,--no-demangle", probe, *extra, f"-Wl,-Map={out / (tag + '.map')}",
            "-o", program, providers=args.objects if extra else None)
        programs.append(str(program))
    names = run(programs[0]).split()
    unknown = set(args.only) - set(names)
    if unknown:
        raise SystemExit(f"unknown tests: {sorted(unknown)}")
    supplied = {t: owners(p, out / f"{t}.map") for t, p in zip(("musl", "velc"), programs)}
    for name in names:
        for symbol in SYMBOLS.get(name, [name]):
            reference, ours = (supplied[t].get(symbol, "") for t in ("musl", "velc"))
            if "libc.a(" not in reference or not re.search(r"/(\w+)\.o$", ours) \
                    or pathlib.Path(ours) not in objects:
                raise SystemExit(f"{symbol}: wrong provider: {reference!r}, {ours!r}")
    selected = args.only or names
    # Long-running tests first, so the pool stays balanced.
    order = sorted(selected, key=lambda n: (n[0] != "c", n))
    with futures.ProcessPoolExecutor(args.jobs) as pool:
        results = sorted(pool.map(compare, [(n, programs, args.random, args.seed) for n in order]))
    report = {n: {"calls": t, "different": sum(k.values()), "kinds": k, "max_ulp": w, "samples": s}
              for n, t, k, w, s in results}
    (out / "report.json").write_text(json.dumps(report, indent=1) + "\n")
    calls = sum(r["calls"] for r in report.values())
    different = {n: r for n, r in report.items() if r["different"]}
    for name, r in different.items():
        print(f"DIFF {name}: {r['different']}/{r['calls']} {r['kinds']} max_ulp={r['max_ulp']}")
    print(f"{len(report)} tests, {calls} calls, {len(report) - len(different)} tests identical, "
          f"{sum(r['different'] for r in different.values())} calls differ")
    return bool(different)


if __name__ == "__main__":
    sys.exit(main())
