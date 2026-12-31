#!/usr/bin/env python3
"""Check round-to-nearest binary64 evaluation error versus the same exact DAG.

These are not error bounds versus libm's mathematical functions. The reduced
arguments, range selection, approximation error and FP state are outside the
trial. Source hashes bind the hand-translated operation graphs to their inputs.
"""
import argparse
import hashlib
from pathlib import Path
import platform
import re
import struct
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
GAPPA_PACKAGE = "gappa_1.4.1-1_arm64.deb"
GAPPA_SHA256 = "e42d37d450f8b51cec8c586c18b765ae4fd0ecd18383a989d0ee979f5a76e73e"
SOURCES = {
    "math/src/logbase.rs": "467c58c006ed6fc9b25a2349b28d0d8b0d80ecd981063fd442b8d82add36ce1d",
    "math/src/logbase/table.rs": "cb2c2083f1fba8df832f3f5a7ce7e15635135cb548cf4abd11b3448f3088677c",
    "math/src/exp.rs": "1b310e108a0053a1023f5e49aa93828c8d391ece31ae88345d396a6826d05205",
    "math/src/hyper.rs": "b735bcdf122899a7907ba681dc63da6b17f737eef87596fe44fdaa7c8ef5e226",
    "math/src/trig.rs": "91f10acb4cbe1f11ecca30848456ad94a3c977a9c14f3f62a2bda5984c56346a",
    "c/src/math.rs": "f6ab9c71d86f88a0cda3123bfffc26290265afe01b250d3b3cb14d508d054319",
    "erf/src/standalone.rs": "6780372bee27e63e1dbd6ec94d0614268fa78b00e5f01697273ebab32a0d101f",
    "gamma/src/standalone.rs": "0d06c6dec5a923788043a1985794c461a0af9cd0541a030af4f011f8994b1da6",
}


def constants(text, begin, end, names):
    part = text.split(begin, 1)[1].split(end, 1)[0]
    values = re.findall(r"0x([0-9a-f]{16})\b", part)
    if len(values) != len(names):
        raise SystemExit(f"unexpected coefficients after {begin}")
    out = []
    for name, bits in zip(names, values):
        value = struct.unpack(">d", bytes.fromhex(bits))[0]
        num, den = value.as_integer_ratio()
        out.append(f"{name} = {num}b{1 - den.bit_length()};")
    return "\n".join(out) + "\n"


def models(src):
    log = src["math/src/logbase/table.rs"]
    coeff = (constants(log, "INV_HI:", "];", ["ih"]) + constants(log, "INV_LO:", "];", ["il"])
             + constants(log, "NEAR:", "];", [f"a{i}" for i in range(10)]))
    yield "log2-AArch64-near", coeff, "x in [-1b-6,1b-6]", 45, """
h = rnd(x*ih); l = rnd(rnd(x*il) + rnd(x*ih-h));
z = rnd(x*x); w = rnd(z*z); p = rnd(z*rnd(a0+rnd(x*a1)));
y = rnd(h+p); v = rnd(l+rnd(rnd(h-y)+p));
u0 = rnd(rnd(a2+rnd(x*a3))+rnd(z*rnd(a4+rnd(x*a5))));
u1 = rnd(rnd(a6+rnd(x*a7))+rnd(z*rnd(a8+rnd(x*a9))));
out = rnd(y+rnd(v+rnd(w*rnd(u0+rnd(w*u1)))));
"""
    coeff = constants(src["erf/src/standalone.rs"], "m(8.0, x)", "),\n        ),", ["a"])
    yield "erf-tiny", coeff, "x in [-1b-30,1b-30]", 78, """
out = rnd(0.125*rnd(rnd(8*x)+rnd(a*x)));
"""
    yield "cosh-expm1-combine", "", "x in [0,1]", 47, """
z = rnd(x*x); v = rnd(1+x);
out = rnd(1+rnd(z/rnd(v+v)));
"""
    gamma = src["gamma/src/standalone.rs"]
    coeff = (constants(gamma, "const NUM:", "];", [f"a{i}" for i in range(13)])
             + constants(gamma, "const DEN:", "];", [f"b{i}" for i in range(13)]))
    chain = "n12 = a12; d12 = b12;\n" + "\n".join(
        f"n{i} = rnd(rnd(n{i+1}*x)+a{i}); d{i} = rnd(rnd(d{i+1}*x)+b{i});"
        for i in range(11, -1, -1))
    yield "tgamma-Lanczos-rational", coeff, "x in [1,2]", 21, chain + "\nout = rnd(n0/d0);\n"
    coeff = constants(src["c/src/math.rs"], "static EXP:", "];", ["inv", "hi", "lo", "a", "b", "c", "d"])
    yield "exp-correction-poly", coeff, "x in [-1b-8,1b-8]", 54, """
z = rnd(x*x); p = rnd(z*rnd(a+rnd(x*b))); q = rnd(rnd(z*z)*rnd(c+rnd(x*d)));
out = rnd(rnd(x+p)+q);
"""
    trig = src["math/src/trig.rs"]
    coeff = constants(trig, "const S1: f64 =", "const C1:", [f"s{i}" for i in range(1, 7)])
    yield "sincos-sine-direct", coeff, "x in [-0.5,0.5]", 46, """
z = rnd(x*x); w = rnd(z*z); v = rnd(z*x);
r = rnd(rnd(s2+rnd(z*rnd(s3+rnd(z*s4))))+rnd(rnd(z*w)*rnd(s5+rnd(z*s6))));
out = rnd(x+rnd(v*rnd(s1+rnd(z*r))));
"""
    coeff = constants(trig, "const C1: f64 =", "const C6:", [f"c{i}" for i in range(1, 6)])
    coeff += constants(trig, "const C6: f64 =", ";", ["c6"])
    yield "sincos-cosine-zero-tail", coeff, "x in [-0.5,0.5]", 46, """
z = rnd(x*x); w = rnd(z*z);
r = rnd(rnd(z*rnd(c1+rnd(z*rnd(c2+rnd(z*c3)))))+rnd(rnd(w*w)*rnd(c4+rnd(z*rnd(c5+rnd(z*c6))))));
h = rnd(0.5*z); t = rnd(1-h);
out = rnd(t+rnd(rnd(rnd(1-t)-h)+rnd(z*r)));
"""


def check(gappa, name, coeff, pre, power, code, out):
    names = set(re.findall(r"\b([a-z][a-z0-9]*)\s*=", code))
    if "out" not in names:
        raise SystemExit(f"missing output for {name}")
    ideal = re.sub(r"\b[a-z][a-z0-9]*\b", lambda m: "e_" + m[0] if m[0] in names else m[0], code)
    ideal = ideal.replace("rnd(", "(")
    source = "@rnd = float<ieee_64, ne>;\n" + coeff + code + ideal + "err = out - e_out;\n"
    start = time.monotonic()
    bound = f"[-1b-{power},1b-{power}]"
    # The false claim asks for an error of at least 1 at a concrete input.
    # The uniform proof includes that input, so a failure is not just a timeout.
    witness = pre.split("[", 1)[1].split(",", 1)[0]
    for suffix, domain, interval in (("", pre, bound), ("-wrong", f"x in [{witness},{witness}]", "[1,2]")):
        case = name + suffix
        path = out / (case + ".g")
        path.write_text(source + f"{{ {domain} -> err in {interval} }}\n")
        run = subprocess.run([gappa, "-Bcoq", str(path)], capture_output=True, text=True, timeout=15)
        (out / (case + ".log")).write_text(run.stderr)
        (out / (case.replace("-", "_") + ".v")).write_text(run.stdout)
        # The pinned Gappa can exhaust part of its search and still emit a
        # complete theorem. A failed search alone is not a negative control.
        accepted = (run.returncode == 0 and "Qed." in run.stdout
                    and "anything can be proved" not in run.stderr)
        refused = (run.returncode == 1 and "maximum number of iterations" not in run.stderr
                   and any(msg in run.stderr for msg in ("some properties were not satisfied", "no contradiction was found")))
        if not (refused if suffix else accepted):
            raise ValueError(f"{case}: unexpected verdict ({run.returncode}): {run.stderr}")
    print(f"{name}: abs error <= 2^-{power} on {pre}; false bound refused at {witness}; "
          f"{time.monotonic()-start:.2f}s", flush=True)


def unpack_gappa(package, directory):
    if hashlib.sha256(package.read_bytes()).hexdigest() != GAPPA_SHA256:
        raise SystemExit("pinned Gappa package SHA-256 mismatch")
    subprocess.run(["dpkg-deb", "--extract", str(package), str(directory)], check=True, timeout=15)
    binary = directory / "usr/bin/gappa"
    subprocess.run([str(binary), "--version"], check=True, timeout=10)
    return binary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--cosh-input", action="store_true", help="also check direct expm1 and compose the cosh bounds")
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "aarch64":
        parser.error("the pinned Gappa package requires native AArch64 Linux")
    src = {}
    for file, digest in SOURCES.items():
        raw = (ROOT / "crates" / ("velc-" + file)).read_bytes()
        if hashlib.sha256(raw).hexdigest() != digest:
            raise SystemExit(f"review the model after a change to {file}")
        src[file] = raw.decode()
    trials = list(models(src))
    if args.cosh_input:
        from cosh_input import model
        if not any((name, pre, power) == ("cosh-expm1-combine", "x in [0,1]", 47)
                   for name, _, pre, power, _ in trials):
            raise SystemExit("cosh combine no longer supplies the required domain and bound")
        trials.append(model(ROOT))
    args.out.mkdir(parents=True, exist_ok=True)
    failures = 0
    with tempfile.TemporaryDirectory(prefix="gappa-pinned-") as tmp:
        directory = Path(tmp)
        package = directory / GAPPA_PACKAGE
        subprocess.run(["curl", "-fLsS", "--retry", "2", "--proto", "=https", "--proto-redir", "=https",
                        f"https://ports.ubuntu.com/ubuntu-ports/pool/universe/g/gappa/{GAPPA_PACKAGE}",
                        "-o", str(package)], check=True, timeout=30)
        gappa = unpack_gappa(package, directory / "tool")
        for trial in trials:
            try:
                check(str(gappa), *trial, args.out)
            except (ValueError, subprocess.TimeoutExpired) as e:
                print(e, flush=True)
                failures += 1
    if args.cosh_input and not failures:
        print("cosh: absolute error <= 2^-46 for 2^-26 <= |x| <= 1/4; "
              "ideal expm1 error <= 2^-60 and dropped coefficient refused at 1/4")
    return bool(failures)


if __name__ == "__main__":
    raise SystemExit(main())
