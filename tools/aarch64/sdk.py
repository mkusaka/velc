#!/usr/bin/env python3
"""Assemble an AArch64 prefix from tools/aarch64/build.py objects.

Layout: include/ (shared headers plus the AArch64 overlay), lib/ (libc.a, the
empty companion archives, libc.so, crt1.o, Scrt1.o, rcrt1.o) and bin/velc-cc. The prefix is
created next to its destination and renamed into place when it is complete.
"""
import argparse
import hashlib
import json
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
sys.path.insert(1, str(ROOT / "tools"))
import build as objects  # noqa: E402
import split_unit  # noqa: E402

SHARED = ROOT / "abi/musl/include"
OVERLAY = ROOT / "abi/musl/aarch64/include"
START = ROOT / "crates/velc-rt/src/crt1_aarch64.S"
DYNAMIC_START = ROOT / "crates/velc-ldso/src/Scrt1_aarch64.S"
PREEMPTIBLE = ROOT / "crates/velc-ldso/src/dynamic.list"
LINKER = "ldso"
# Names that Rust exports between crates are not part of the interface.
PRIVATE = "{ local: _R*; _ZN*; };\n"
EMPTY = ("m", "pthread", "rt", "dl", "util", "resolv", "crypt", "xnet")
RECORD = "velc-sdk.json"
# An empty link_libgcc removes the compiler's implicit library directories.
SPECS = "*link_libgcc:\n\n\n"


def units():
    """Archive members in build.py order. The dynamic linker is interpreter-only."""
    return [unit for unit, *_ in objects.units(None) if unit != LINKER]


def run(*command):
    subprocess.run([str(c) for c in command], check=True)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def headers(dest):
    shutil.copytree(SHARED, dest)
    for path in sorted(OVERLAY.rglob("*.h")):
        target = dest / path.relative_to(OVERLAY)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)


def shared(args, out, present):
    """Link the C library, which is also the program interpreter."""
    script = out.with_suffix(".map")
    script.write_text(PRIVATE)
    run("ld", "-shared", "-e", "_dlstart", f"--dynamic-list={PREEMPTIBLE}", f"--version-script={script}",
        "-soname", "libc.so",
        "-z", "defs", "-z", "now", "-z", "relro", "-z", "text", "-z", "noexecstack",
        "--hash-style=both", "--build-id=sha1", "-o", out,
        *(args.objects / f"{u}.o" for u in present))
    script.unlink()
    listing = subprocess.run(["readelf", "-dW", out], check=True, text=True, capture_output=True).stdout
    if "(NEEDED)" in listing or "(TEXTREL)" in listing or "(RELR)" in listing:
        raise SystemExit("libc.so must be self-contained and position independent")


def archive(args, out, present):
    """One member per public function, so that programs can replace any."""
    blobs = {u: (args.objects / f"{u}.o").read_bytes() for u in present if u != LINKER}
    seen, keep = set(), set()
    for blob in blobs.values():
        defined, optional = split_unit.inspect(blob)
        # Optional and replaceable hooks must stay with the state they serve.
        keep |= optional | (defined & seen)
        seen |= defined
    members = out.parent / "members"
    members.mkdir()
    order = []
    for unit, blob in blobs.items():
        for name, data in split_unit.split(unit, blob, keep).items():
            if name in order:
                raise SystemExit(f"duplicate archive member {name}")
            (members / name).write_bytes(data)
            order.append(name)
    run("ar", "crsD", out, *(members / name for name in order))
    shutil.rmtree(members)


def assemble(args, stage, present):
    headers(stage / "include")
    lib = stage / "lib"
    lib.mkdir()
    for name, define in (("crt1.o", []), ("rcrt1.o", ["-DVELC_STATIC_PIE"])):
        run(args.cc, *define, "-c", START, "-o", lib / name)
    archive(args, lib / "libc.a", present)
    run(args.cc, "-c", DYNAMIC_START, "-o", lib / "Scrt1.o")
    if LINKER in present:
        shared(args, lib / "libc.so", present)
    for name in EMPTY:
        run("ar", "crsD", lib / f"lib{name}.a")
    (lib / "velc-gcc.specs").write_text(SPECS)
    (stage / "bin").mkdir()
    shutil.copy(ROOT / "tools/aarch64/velc-cc", stage / "bin/velc-cc")
    notices = stage / "share/licenses/velc"
    notices.mkdir(parents=True)
    shutil.copyfile(ROOT / "abi/musl/COMPAT-SDK-NOTICE", notices / "COMPAT-SDK-NOTICE")
    shutil.copyfile(ROOT / "abi/musl/aarch64/COMPAT-SDK-NOTICE", notices / "COMPAT-SDK-NOTICE.aarch64")
    shutil.copyfile(ROOT / "THIRD_PARTY_NOTICES.md", notices / "THIRD_PARTY_NOTICES.md")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--objects", type=pathlib.Path, help="build.py output directory")
    cli.add_argument("--prefix", type=pathlib.Path, required=True)
    cli.add_argument("--cc", default="cc")
    cli.add_argument("--allow-missing", action="store_true",
                     help="install an incomplete libc.a and record what is absent")
    cli.add_argument("--headers-only", action="store_true")
    args = cli.parse_args()
    prefix = args.prefix.resolve()
    if prefix.exists() and any(prefix.iterdir()) and not (prefix / RECORD).is_file():
        raise SystemExit(f"{prefix} is not empty and was not made by this script")
    if not args.headers_only:
        if args.objects is None:
            cli.error("--objects is required unless --headers-only is given")
        if platform.machine() != "aarch64" or platform.system() != "Linux":
            raise SystemExit("this lane requires native Linux aarch64")
    present, missing = [], []
    for unit in [] if args.headers_only else [*units(), LINKER]:
        (present if (args.objects / f"{unit}.o").is_file() else missing).append(unit)
    if missing:
        print(f"missing {len(missing)}/{len(units()) + 1} units: {' '.join(missing)}", file=sys.stderr)
        if not args.allow_missing:
            return 1
    prefix.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=prefix.parent, prefix=".velc-sdk-") as tmp:
        stage = pathlib.Path(tmp) / "prefix"
        stage.mkdir()
        if args.headers_only:
            headers(stage / "include")
        else:
            assemble(args, stage, present)
        files = {str(p.relative_to(stage)): digest(p) for p in sorted(stage.rglob("*")) if p.is_file()}
        (stage / RECORD).write_text(json.dumps(
            {"complete": not missing and not args.headers_only, "members": present,
             "missing": missing, "files": files}, indent=1) + "\n")
        if prefix.exists():
            prefix.rename(pathlib.Path(tmp) / "previous")
        stage.rename(prefix)
    print(f"{prefix}: {len(present)}/{len(units()) + 1} units, {len(files)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
