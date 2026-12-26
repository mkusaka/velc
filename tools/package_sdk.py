#!/usr/bin/env python3
"""Create a deterministic, local-use SDK archive; never install into the host."""
import argparse
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import tarfile
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ("crt1.o","rcrt1.o","Scrt1.o","libvelc.a","libc.so")
RECORD = "sdk-build-inputs.json"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def pack_json(data):
    return (json.dumps(data, sort_keys=True, indent=2)+"\n").encode()


def regular(path):
    require(path.is_file() and not path.is_symlink(), f"not a regular file: {path.name}")
    return path.read_bytes()


def source_inputs():
    pins = json.loads(regular(ROOT/"verification/reviewed.json"))
    key = "abi/musl/include/"
    files = {p.relative_to(ROOT).as_posix() for p in (ROOT/key).rglob("*") if p.is_file()}
    require(files == {p for p in pins if p.startswith(key)}, "SDK include inventory differs")
    result = {}
    for name in sorted(files | {"tools/velc-cc"}):
        data = regular(ROOT/name)
        require(sha(data) == pins[name]["sha256"], f"SDK source digest differs: {name}")
        result["bin/velc-cc" if name=="tools/velc-cc" else name] = data
    return result


LOCKED_ALIAS_TARGETS = ("clearerr", "feof", "ferror", "fflush", "fgets", "fileno", "fputs", "fread", "fwrite")


def alias_observations(path, dynamic):
    table = "--dyn-syms" if dynamic else "--syms"
    rows = {}
    for line in subprocess.check_output(["readelf", "-W", table, path], text=True).splitlines():
        f = line.split()
        if len(f) == 8 and f[6].isdecimal() and f[3] == "FUNC" and f[4] in ("WEAK","GLOBAL") and f[5] == "DEFAULT":
            rows[f[7]] = f
    values = {}
    for name in LOCKED_ALIAS_TARGETS:
        weak = name + "_unlocked"
        require(name in rows and weak in rows and rows[name][4] == "GLOBAL" and rows[weak][4] == "WEAK",
                "missing stdio weak/strong alias owner")
        values[name] = (rows[name][6], rows[name][1]) == (rows[weak][6], rows[weak][1])
    return values


def stamp(stage, profile):
    source = regular(ROOT/"verification/reviewed.json")
    sums = dict((p,h) for h,p in (l.split(None,1) for l in regular(stage/"SHA256SUMS").decode().splitlines()))
    hashes = {}
    for name in RUNTIME:
        digest = sha(regular(stage/name))
        require(sums.get(name) == digest, f"shipped runtime digest differs: {name}")
        hashes[name] = digest
    proof_blob = regular(stage/"stdio-verification.json")
    require(sums.get("stdio-verification.json")==sha(proof_blob), "stdio verifier report does not match staged manifest")
    proof = json.loads(proof_blob)
    result = proof["verification-results"]
    require(result["success"] and result["is-verifying-entire-crate"] and result["errors"]==0,
            "incomplete stdio verifier result")
    actual = {name.rsplit("::",1)[-1] for name in proof["func-details"]}
    shared = {"delimiter_span","line_growth","line_admits","fresh_equal"}
    expect_compat = profile in ("getdelim-musl126", "stdio-musl126")
    own, other = ("signed_equal","unsigned_equal") if expect_compat else ("unsigned_equal","signed_equal")
    require(shared <= actual and own in actual and other not in actual,
            "selected delimiter policy disagrees with compiled proof inventory")
    archive_member = subprocess.check_output(["ar","p",stage/"libvelc.a","stdio.o"])
    member_sha = sha(archive_member)
    require(sums.get("stdio.o")==sums.get("stdio-rustc.o")==member_sha,
            "packaged stdio is not the verified and ordinary-equal stage member")
    with tempfile.NamedTemporaryFile(prefix="velc-stdio-member-") as f:
        f.write(archive_member)
        f.flush()
        obj_aliases = alias_observations(f.name, False)
    dso_aliases = alias_observations(stage/"libc.so", True)
    expect_join = profile == "stdio-musl126"
    require(obj_aliases == dso_aliases and all(flag == expect_join for flag in obj_aliases.values()),
            "selected stdio aliases disagree with the compiled archive or shared object")
    return {"schema":4, "stdio_unlocked_aliases":"musl-1.2.6" if expect_join else "native-unlocked",
            "reviewed_build_inputs_sha256":sha(source), "profile":profile,
            "stdio_member_sha256":member_sha,
            "getdelim_policy":"musl-1.2.6" if profile in ("getdelim-musl126", "stdio-musl126") else "posix-unsigned-byte",
            "runtime":hashes, "proof_ledger_sha256":sha(regular(stage/"proof-ledger.json"))}


def emit(stage, dest):
    data = regular(stage/RECORD)
    receipt = json.loads(data)
    profile = receipt["profile"]
    require(profile in ("default","sse2","avx2","getdelim-musl126","stdio-musl126"), "unknown profile")
    require(receipt == stamp(stage,profile), "runtime receipt and source/build inputs differ")
    items = source_inputs()
    for name in RUNTIME:
        items["target/velc/"+name] = regular(stage/name)
        require(sha(items["target/velc/"+name]) == receipt["runtime"][name], "runtime changed during staging")
    ledger = regular(stage/"proof-ledger.json")
    require(sha(ledger)==receipt["proof_ledger_sha256"], "ledger changed during staging")
    items["evidence/proof-ledger.json"] = ledger
    items["evidence/"+RECORD] = data
    items["README.md"] = regular(ROOT/"docs/SDK-BUNDLE.md")
    notices = {p for p in (ROOT/"crates").rglob("*") if p.is_file() and
               (p.name.startswith(("LICENSE","COPYING","NOTICE","COPYRIGHT")) or p.name.endswith("-NOTICE"))}
    for path in sorted(notices | {ROOT/"THIRD_PARTY_NOTICES.md", ROOT/"abi/musl/COMPAT-SDK-NOTICE"}):
        items["notices/"+path.relative_to(ROOT).as_posix()] = regular(path)
    items["SHA256SUMS"] = "".join(f"{sha(b)}  {n}\n" for n,b in sorted(items.items())).encode()
    require(dest.parent.is_dir(), "create the parent output directory first")
    # Hard-link the finished sibling temporary file. This publication never
    # overwrites a previous file, symlink or directory, even in a race.
    with tempfile.NamedTemporaryFile(dir=dest.parent) as tmp:
        with gzip.GzipFile(fileobj=tmp, filename="", mode="wb", mtime=0, compresslevel=6) as gz:
            with tarfile.open(fileobj=gz, mode="w|", format=tarfile.USTAR_FORMAT) as tf:
                for name,raw in sorted(items.items()):
                    i=tarfile.TarInfo("velc-sdk/"+name)
                    i.mode=0o755 if name in {"bin/velc-cc","target/velc/libc.so"} else 0o644
                    i.size=len(raw)
                    tf.addfile(i, io.BytesIO(raw))
        tmp.flush()
        os.link(tmp.name,dest)
    print(f"SDK archive written: {dest.name}; {len(items)} files; profile={profile}")


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    sub=cli.add_subparsers(dest="cmd",required=True)
    record=sub.add_parser("record",help="internal end-of-build packaging receipt; not a signature")
    record.add_argument("stage", type=Path);record.add_argument("profile", choices=("default","sse2","avx2","getdelim-musl126","stdio-musl126"))
    record.add_argument("review_start",help="sha256 of reviewed inputs as captured before this build")
    pkg=sub.add_parser("create",help="create new archive from a build of this source; refuses overwrite")
    pkg.add_argument("--stage",type=Path,default=Path("target/velc"));pkg.add_argument("--output",type=Path,required=True)
    a=cli.parse_args()
    if a.cmd == "record":
        value=stamp(a.stage,a.profile)
        require(value["reviewed_build_inputs_sha256"]==a.review_start,"reviewed inputs changed during build")
        (a.stage/RECORD).write_bytes(pack_json(value))
    else:
        emit(a.stage,a.output)


if __name__=="__main__":
    try: main()
    except (ValueError,OSError,KeyError) as exc: raise SystemExit(str(exc))
