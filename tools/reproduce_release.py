#!/usr/bin/env python3
"""Rebuild one trusted velc source archive independently twice, or inspect two existing targets."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import subprocess
import tarfile

ARCHES = ("velc", "sse2", "avx2")


def need(test, why):
    if not test:
        raise ValueError(why)


def digest(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def unpack(archive, dest):
    dest.mkdir(mode=0o700)
    seen = set()
    total = 0
    with tarfile.open(archive, "r|*") as f:
        for m in f:
            parts = PurePosixPath(m.name).parts
            need(parts and parts[0] == "velc" and not any(v in {"..", ".git", ".refs", ".build", ".toolchain", "target"} for v in parts), "unexpected archive path")
            name = "/".join(parts)
            need(name == m.name.rstrip("/") and name not in seen and len(seen) < 50000, "duplicate or noncanonical member")
            seen.add(name)
            p = dest.joinpath(*parts)
            if m.isdir():
                p.mkdir(mode=0o700, exist_ok=True, parents=True)
                continue
            need(m.isreg() and len(parts) >= 2 and 0 <= m.size <= 32 * 1024**2, "expected bounded regular source file")
            total += m.size
            need(total <= 300 * 1024**2, "source archive too large")
            p.parent.mkdir(exist_ok=True, parents=True)
            with f.extractfile(m) as src, p.open("xb") as writer:
                shutil.copyfileobj(src, writer)
            need(p.stat().st_size == m.size, "incomplete member")
            p.chmod(0o755 if m.mode & 0o111 else 0o644)
    root = dest / "velc"
    for marker in ("Makefile", "tools/build.sh", "verification/components.py", "verification/reviewed.json"):
        need((root / marker).is_file(), "missing project input: " + marker)
    return root


def inventory(root):
    paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=root).split(b"\0")
    result = {}
    for s in paths:
        if not s or s.startswith(b"evidence/"):
            continue
        p = root / os.fsdecode(s)
        need(p.is_file() and not p.is_symlink(), "operational source is not a regular file")
        result[os.fsdecode(s)] = (digest(p), bool(p.stat().st_mode & stat.S_IXUSR))
    need(len(result) > 0, "empty source")
    return result


def build_profiles(root):
    # A profile introduced by operative sources must be present in BOTH builds;
    # do not infer optionality from a missing output directory.
    if (root/"tests/stdio-alias-policy/full-profile.py").is_file():
        return (*ARCHES, "getdelim-musl126", "stdio-musl126")
    return (*ARCHES, "getdelim-musl126") if (root/"tests/fgetln/profile-pair.py").is_file() else ARCHES


def snapshot(root):
    result = {}
    for arch in build_profiles(root):
        d = root / "target" / arch
        need((d/"SHA256SUMS").is_file(),"missing required profile: "+arch)
        files = {}
        for line in (d / "SHA256SUMS").read_text().splitlines():
            match = re.fullmatch(r"([a-f0-9]{64}) [ *]([A-Za-z0-9_.+-]+)", line)
            need(match is not None, "invalid release manifest entry")
            sha, name = match.groups()
            p = d / name
            need(name not in files and p.is_file() and not p.is_symlink() and digest(p) == sha, "manifest mismatch: " + arch + "/" + name)
            files[name] = sha
        compiled = {p.name: digest(p) for p in d.iterdir() if p.suffix in {".o", ".so", ".a"} and p.is_file() and not p.is_symlink()}
        need({"libvelc.a","libvelc.so","libc.so","crt1.o","Scrt1.o","rcrt1.o","normal.o","verified.o"} <= compiled.keys(), "incomplete native profile: " + arch)
        # SHA256SUMS defines shipped release inputs. Extra lint/closure probes
        # are not in that manifest but are independently compared on both sides.
        need({"libvelc.a", "libvelc.so", "libc.so", "crt1.o", "Scrt1.o", "rcrt1.o", "normal.o", "verified.o"} <= files.keys(), "release entry omitted from manifest")
        need(all(name in compiled for name in files if Path(name).suffix in {".a",".so",".o"}), "missing native artifact")
        proofs = {}
        for p in sorted(d.glob("*verification.json")):
            need(p.name in files, "proof report outside build manifest")
            j = json.loads(p.read_text())
            s = j["verification-results"]
            need(s.get("success") is True and s.get("errors") == 0 and s.get("is-verifying-entire-crate") is True and s.get("verified", 0) > 0, "incomplete proof: " + p.name)
            detail = sorted(j["func-details"])
            need(detail, "empty proof detail: " + p.name)
            proofs[p.name] = {"verdict": s, "functions_sha256": hashlib.sha256(json.dumps(detail, separators=(",",":")).encode()).hexdigest()}
        need({"verification.json", "runtime-verification.json"} <= proofs.keys(), "missing core proof")
        result[arch] = {"compiled": compiled, "proofs": proofs}
    return result


def compare(a, b):
    need(set(a) == set(b), "release profile set mismatch")
    for arch in a:
        for field in ("compiled", "proofs"):
            left, right = a[arch][field], b[arch][field]
            differing = sorted(k for k in set(left)|set(right) if left.get(k) != right.get(k))
            need(not differing, f"{arch}/{field} mismatch: {differing[:8]}")


def run(args):
    archive = args.archive.resolve(strict=True)
    out = args.output.absolute()
    need(re.fullmatch(r"[a-f0-9]{64}", args.sha256) and digest(archive) == args.sha256, "archive SHA-256 mismatch")
    refs, tools = (p.resolve(strict=True) for p in (args.refs, args.tools))
    need((refs / "musl-prefix/bin/musl-gcc").is_file() and (tools / "verus-x86-linux/verus").is_file(), "prepared pinned references and toolchain are required")
    out.mkdir(mode=0o700, parents=False, exist_ok=False)
    env = {k:v for k,v in os.environ.items() if not k.startswith(("GIT_", "CARGO_", "LD_", "VELC_", "MUSL_", "RUSTUP_", "RUSTC_", "CCACHE_", "PYTHON", "BASH_FUNC_")) and k not in {"MAKEFLAGS","MFLAGS","RUSTFLAGS","RUSTC_WRAPPER","RUSTUP_TOOLCHAIN","CC","CFLAGS","CXX","LDFLAGS","CPATH","C_INCLUDE_PATH","CPLUS_INCLUDE_PATH","OBJC_INCLUDE_PATH","GCC_EXEC_PREFIX","COMPILER_PATH","LIBRARY_PATH","CPPFLAGS","CDPATH","SHELLOPTS","BASHOPTS","BASH_ENV","ENV","MAKEFILES","MAKEOVERRIDES"}}
    env.update(VELC_REFS=str(refs), VELC_TOOLS=str(tools), LC_ALL="C", GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
    roots = []
    for name in ("first","second"):
        need(digest(archive) == args.sha256, "archive changed before extraction")
        roots.append(unpack(archive, out / name))
        need(digest(archive) == args.sha256, "archive changed during extraction")
    inventories = []
    for root in roots:
        for cmd in (["git","init","-q","-b","main"], ["git","add","-f","--","."], ["git","-c","user.name=release-replay","-c","user.email=replay@localhost","commit","-qm","Extracted pinned source"]):
            subprocess.run(cmd, cwd=root, env=env, check=True)
        inventories.append(inventory(root))
    need(inventories[0] == inventories[1], "input files or executable bits differ")
    checkpoints, profiles, logs = [], [], []
    for root in roots:
        log = root.parent / "full.log"
        with log.open("xb") as stream:
            subprocess.run(["make","check","applications"], cwd=root, env=env, stdout=stream, stderr=subprocess.STDOUT, check=True)
        subprocess.run(["bash","-ec",'source tools/env.sh; python3 verification/boundary.py --negative; python3 tools/checkpoint.py "$1"',"replay",str(log)], cwd=root, env=env, check=True)
        need(inventory(root) == inventories[0], "operative source changed during replay")
        checkpoints.append(json.loads((root/"evidence/checkpoint.json").read_text())["source_manifest_sha256"])
        profiles.append(snapshot(root))
        logs.append(digest(log))
    compare(*profiles)
    need(checkpoints[0] == checkpoints[1], "checkpoint source manifests differ")
    report = {"scope":"two complete invocations and their verified artifacts; not full libc correctness or compatibility", "archive_sha256":args.sha256,"operative_sources":len(inventories[0]),"source_manifest_sha256":checkpoints[0],"full_log_sha256":logs,"profiles":profiles[0]}
    (out/"reproduction.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
    print("PASS two full independent runs and release artifact comparison:", out/"reproduction.json")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="command", required=True)
    r = sub.add_parser("run")
    for n in ("archive","output","refs","tools"):
        r.add_argument("--"+n,type=Path,required=True)
    r.add_argument("--sha256",required=True)
    i = sub.add_parser("compare",help="compare current artifacts only; does not attest two invocations")
    i.add_argument("first",type=Path); i.add_argument("second",type=Path)
    args = p.parse_args()
    if args.command == "run":
        run(args)
    else:
        left, right = args.first.resolve(strict=True), args.second.resolve(strict=True)
        need(left != right, "distinct target roots required")
        a, b = snapshot(left), snapshot(right); compare(a,b)
        print("Artifact comparison only; no full invocation attestation:", {k:(len(v["compiled"]),len(v["proofs"])) for k,v in a.items()})
if __name__ == "__main__":
    main()
