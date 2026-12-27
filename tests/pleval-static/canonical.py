#!/usr/bin/env python3
"""Verify the actual prospective release owner; never insert an archive member."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
ROLE = "src/musl/pleval-static.exe"
PIN = "18e28496adee3d84fefdda6efcb9c5b8996a2398"
VERIFY_COMMIT = "c2ee7483d80a0141c54b29955b53c1b4f8774bf6"
MUSL_A = "c9fec8b16716f16a11c2e757edbc0cfd1ee5bbd132141f68d2f960781662627d"
OWNED = "44 owned prefix/value/errno checks passed\n"
ARTIFACTS = ("crt1.o", "libvelc.a", "libc.so", "libvelc.so", "pleval.o",
             "pleval-rustc.o", "pleval-verification.json", "interpreter.map")
COMPILE_INPUTS = ("fixture.o", "upstream.o", "print.o")
ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "TZ": "UTC", "GIT_OPTIONAL_LOCKS": "0"}


def need(ok, message):
    if not ok:
        raise ValueError(message)


def digest(file):
    need(file.is_file() and not file.is_symlink(), f"missing or unowned regular file: {file.name}")
    return sha256(file.read_bytes()).hexdigest()


def invoke(argv, cwd):
    p = subprocess.run(list(map(str, argv)), cwd=cwd, env=ENV, stdin=subprocess.DEVNULL,
                       capture_output=True, timeout=12)
    return {"returncode": p.returncode, "stdout": p.stdout.decode("utf-8", "strict"),
            "stderr": p.stderr.decode("utf-8", "strict")}


def checked(argv, cwd):
    r = invoke(argv, cwd)
    need(r["returncode"] == 0, f"failed command: {argv[0]}: {r['stderr']}")
    return r["stdout"]


def code_bytes(argv, cwd):
    return subprocess.check_output(list(map(str, argv)), cwd=cwd, env=ENV, timeout=12)


def local_sym(text, binding, visibility):
    return [line.split() for line in text.splitlines()
            if re.search(rf"\bFUNC\s+{binding}\s+{visibility}\s+\d+\s+__pleval$", line)]


def stage_receipt(stage):
    files = {n: digest(stage / n) for n in ARTIFACTS}
    need(files["pleval.o"] == files["pleval-rustc.o"], "ordinary differs from verified")
    proof = json.loads((stage / "pleval-verification.json").read_text())
    verdict = proof["verification-results"]
    need(proof["verus"]["commit"] == VERIFY_COMMIT and verdict["success"] is True
         and verdict["is-verifying-entire-crate"] is True
         and verdict["encountered-error"] is False and verdict["encountered-vir-error"] is False
         and type(verdict["verified"]) is int and verdict["verified"] >= 19
         and verdict["errors"] == 0, "wrong proof verdict")
    # Reuse the exact normal-build gate: proof function IDs and trust checks.
    checked(["python3", ROOT / "verification/static.py", "pleval", stage / "pleval-verification.json"], ROOT)
    need(checked(["ar", "t", "libvelc-units.a"], stage).splitlines().count("pleval.o") == 1,
         "missing or duplicate canonical member")
    payload = code_bytes(["ar", "p", "libvelc-units.a", "pleval.o"], stage)
    need(sha256(payload).hexdigest() == files["pleval.o"], "archive member differs")
    nm = checked(["nm", "-A", "-g", "--defined-only", "libvelc-units.a"], stage)
    owners = [line for line in nm.splitlines() if re.search(r"\b__pleval$", line)]
    need(len(owners) == 1 and re.match(r"libvelc-units\.a:pleval\.o:.*\bT __pleval$", owners[0]),
         "not exactly one strong hidden leaf owner")
    hidden = local_sym(checked(["readelf", "-Ws", "pleval.o"], stage), "GLOBAL", "HIDDEN")
    need(len(hidden) == 1, "leaf is not GLOBAL HIDDEN FUNC")
    for f in ("libc.so", "libvelc.so"):
        dyn = checked(["readelf", "--dyn-syms", "-W", f], stage)
        need(not re.search(r"\b__pleval(?:\s|@|$)", dyn), f"unexpected public export from {f}")
    local = local_sym(checked(["readelf", "-Ws", "libc.so"], stage), "LOCAL", "DEFAULT")
    need(len(local) == 1, "interpreter omitted hidden member")
    map_text = (stage / "interpreter.map").read_text()
    mapped = re.findall(r"(?m)^\s*\.text\.__pleval\s+(0x[0-9a-f]+)\s+(0x[0-9a-f]+)"
                        r"\s+[^\n]*libvelc-units\.a\(pleval\.o\)$", map_text)
    need(len(mapped) == 1 and tuple(int(v, 16) for v in mapped[0]) ==
         (int(local[0][1], 16), int(local[0][2])), "interpreter section not owned by leaf")
    return {
        "artifact_sha256": files, "verification": {"verified": verdict["verified"], "errors": 0},
        "abi": {"archive": "GLOBAL HIDDEN FUNC", "interpreter": "LOCAL DEFAULT FUNC",
                "dynamic_entries": 0, "interpreter_address_and_size": list(mapped[0])},
    }


def source_receipt(src, musl):
    lock = json.loads((HERE / "source-lock.json").read_text())
    need(lock["commit"] == PIN and checked(["git", "rev-parse", "HEAD"], src).strip() == PIN,
         "fixed upstream commit mismatch")
    need(set(lock["files"]) == {"src/musl/pleval.c", "src/musl/pleval.mk", "src/common/print.c",
                                "src/common/test.h"}, "unexpected source input list")
    for name, value in lock["files"].items():
        actual = (src / name).read_bytes()
        need(digest(src / name) == value == sha256(code_bytes(["git", "show", PIN + ":" + name], src)).hexdigest()
             and sha256(actual).hexdigest() == value, "upstream bytes changed: " + name)
    need(digest(musl / "lib/libc.a") == MUSL_A, "wrong fixed musl")
    return lock["files"]


def owned_exe(path, cwd):
    elf = checked(["readelf", "-lWd", path], cwd)
    need(not re.search(r"^\s*(INTERP|DYNAMIC)\s|\(NEEDED\)", elf, re.M)
         and not checked(["nm", "-u", path], cwd).strip(), "not owned static ELF")
    return digest(cwd / path)


def run_role(stage, out, upstream, musl, profile):
    out.mkdir()
    snapshot = stage_receipt(stage)
    files = source_receipt(upstream, musl)
    cc = musl / "bin/musl-gcc"
    opts = ["-std=c99", "-D_POSIX_C_SOURCE=200809L", "-fno-builtin", "-frounding-math",
            "-O2", "-w", "-I", upstream / "src/common"]
    inputs = ((HERE/"fixture.c", "fixture.o", ["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-fno-builtin"]),
              (upstream/"src/musl/pleval.c", "upstream.o", opts),
              (upstream/"src/common/print.c", "print.o", opts))
    for src, obj, flags in inputs:
        checked([cc, *flags, "-c", src, "-o", obj], out)
    for f in ("fixture.o", "upstream.o"):
        need(re.search(r"\bU __pleval$", checked(["nm", "-u", f], out), re.M),
             "actual object lacks reference")
    artifacts = {}
    roles = {}
    for tag, objs in (("upstream", ["upstream.o", "print.o"]), ("owned", ["fixture.o"])):
        roles[tag] = {}
        for arm in ("musl", "velc"):
            name = tag + "-" + arm
            mapfile = name + ".map"
            args = ([cc, "-static", "-no-pie", "-Wl,-Map," + mapfile, *objs, "-o", name] if arm == "musl"
                    else ["ld", "-static", "-z", "noexecstack", "-Map", mapfile,
                          stage/"crt1.o", *objs, stage/"libvelc.a", "-o", name])
            checked(args, out)
            marker = "libc.a(pleval.lo)" if arm == "musl" else "libvelc.a(pleval-__pleval.o)"
            need(marker in (out/mapfile).read_text(), "wrong link owner")
            artifacts[name] = owned_exe(name, out)
            roles[tag][arm] = invoke([out/name], out)
    need(snapshot == stage_receipt(stage) and files == source_receipt(upstream, musl),
         "candidate or references altered during compare")
    report = {
        "schema": 1, "profile": profile, "role": ROLE, "upstream_commit": PIN,
        "baseline_sha256": {"libc.a": MUSL_A}, "tests_hashes": files,
        "fixture_sha256": digest(HERE / "fixture.c"),
        "stage": snapshot, "cases": roles, "executables": artifacts,
        "objects": {n: digest(out/n) for n in COMPILE_INPUTS},
    }
    (out/"report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return report


def verify_report(r, file, stage, profile):
    need(r["schema"] == 1 and r["profile"] == profile and r["role"] == ROLE
         and r["upstream_commit"] == PIN and r["baseline_sha256"] == {"libc.a": MUSL_A},
         "wrong static role")
    need(r["stage"] == stage_receipt(stage), "wrong built stage/proof/archive or real interpreter")
    need(r["tests_hashes"] == json.loads((HERE/"source-lock.json").read_text())["files"]
         and r["fixture_sha256"] == digest(HERE/"fixture.c"), "wrong fixture sources")
    need(set(r["cases"]) == {"upstream", "owned"} and set(r["objects"]) == set(COMPILE_INPUTS)
         and set(r["executables"]) == {"upstream-musl", "upstream-velc", "owned-musl", "owned-velc"},
         "missing/extra evidence")
    for filename, value in r["objects"].items():
        need(digest(file.parent/filename) == value, "wrong compiled test object")
    for tag, expected in (("upstream", ""), ("owned", OWNED)):
        need(set(r["cases"][tag]) == {"musl", "velc"}, "both real arms required")
        for arm, row in r["cases"][tag].items():
            need(type(row.get("returncode")) is int
                 and row == {"returncode": 0, "stdout": expected, "stderr": ""}, "actual upstream/fixture failed")
            name = tag + "-" + arm
            need(r["executables"][name] == owned_exe(name, file.parent), "wrong retained static ELF")
            anchor = "libc.a(pleval.lo)" if arm == "musl" else "libvelc.a(pleval-__pleval.o)"
            need(anchor in (file.parent/(name+".map")).read_text(), "wrong retained static map owner")


def main():
    parser = ArgumentParser()
    parser.add_argument("--profile", choices=("velc", "sse2", "avx2"), required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--musl", type=Path)
    parser.add_argument("--src", type=Path)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--out", type=Path)
    group.add_argument("--verify-report", type=Path)
    args = parser.parse_args()
    stage = args.candidate.resolve()
    if args.out is not None:
        need(args.src is not None and args.musl is not None, "need --src and --musl")
        out = args.out.resolve()
        report = run_role(stage, out, args.src.resolve(), args.musl.resolve(), args.profile)
        file = out/"report.json"
    else:
        file = args.verify_report
        report = json.loads(file.read_text())
    verify_report(report, file, stage, args.profile)
    if args.out is not None:
        print(f"PASS fixed hidden pleval static {args.profile}: 1 upstream role and 44 owned checks")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as exc:
        raise SystemExit(f"pleval canonical gate: {exc}")
