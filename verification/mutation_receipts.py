#!/usr/bin/env python3
"""Bind each global Verus mutation to its actual entry, changed input, and verdict."""
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys


def need(value, message):
    if not value:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def plan(path):
    rows = {}
    for row in path.read_text().splitlines():
        if row.startswith("#"):
            continue
        case, crate, entry, mutation, clean = row.split("\t")
        need(re.fullmatch(r"[a-z0-9_-]+", case) and case not in rows, "duplicate/invalid case")
        for name in (entry, mutation, clean):
            p = PurePosixPath(name)
            need(not p.is_absolute() and ".." not in p.parts and str(p) == name, "unexpected source path")
        need(clean.startswith("crates/") and mutation.endswith(".rs"), "unbound production input")
        rows[case] = (crate, entry, mutation, clean)
    need(bool(rows), "empty owner plan")
    return rows


def binding(root, scratch, rows, args):
    need(args.count("-o") == 1 and args.count("--crate-name") == 1 and
         "--compile" in args and "--output-json" in args, "expected an emitting JSON verifier invocation")
    need("--emit=obj" in args or any(x == "--emit" and y == "obj" for x, y in zip(args, args[1:])), "not an object compilation")
    obj = Path(args[args.index("-o") + 1]).absolute()
    case = obj.stem
    need(case in rows and obj.parent == scratch and obj.suffix == ".o" and not obj.exists(), "unexpected output or stale object")
    crate, entry, mutation, clean = rows[case]
    actual = [Path(x).absolute() for x in args if x.endswith(".rs")]
    need(actual == [scratch/entry] and args[args.index("--crate-name")+1] == crate, "wrong compiler input/owner: "+case)
    for x, bound in ((actual[0],scratch),(scratch/mutation,scratch),(root/clean,root)):
        need(x.is_file() and x.resolve() == x and x.is_relative_to(bound), "source not in expected tree")
    clean_sha, mutated_sha = digest(root/clean), digest(scratch/mutation)
    need(clean_sha != mutated_sha, "declared mutation unchanged: "+case)
    return obj, {"case":case, "crate":crate, "entry":entry, "modified":mutation, "original":clean,
                 "entry_sha256":digest(actual[0]), "original_sha256":clean_sha, "modified_sha256":mutated_sha}


def verdict(rc, raw, emitted):
    v = json.loads(raw)["verification-results"]
    need(rc > 0 and not emitted and v.get("success") is False and
         v.get("encountered-error") is True and v.get("encountered-vir-error") is False and
         type(v.get("errors")) is int and v["errors"] > 0 and
         type(v.get("verified")) is int and v["verified"] >= 0, "not an actual failed verification with no output")
    return {"verified":v["verified"],"errors":v["errors"],"compiler_exit":rc,"object_emitted":False}


def run(root, scratch, real, args):
    rows = plan(root/"verification/mutation-owners.tsv")
    obj, record = binding(root,scratch,rows,args)
    # Forward the real compiler's bytes and status: existing location- and
    # case-specific diagnostic assertions remain separate mandatory evidence.
    p = subprocess.run([real, *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    sys.stdout.buffer.write(p.stdout); sys.stderr.buffer.write(p.stderr)
    record.update(verdict(p.returncode,p.stdout,obj.exists()))
    with (scratch/"receipts"/(record["case"]+".json")).open("x") as out:
        json.dump(record,out,sort_keys=True)
    return p.returncode


def validate_records(root, rows, receipts):
    need(receipts.keys() == rows.keys(), "missing/unexpected compiler receipts: "+str(sorted(receipts.keys() ^ rows.keys())))
    for case, (crate,entry,mutation,clean) in rows.items():
        r = receipts[case]
        need((r["case"],r["crate"],r["entry"],r["modified"],r["original"]) == (case,crate,entry,mutation,clean)
             and digest(root/clean) == r["original_sha256"] != r["modified_sha256"]
             and r["compiler_exit"] > 0 and r["errors"] > 0 and r["object_emitted"] is False, "invalid receipt: "+case)
        need(all(re.fullmatch(r"[0-9a-f]{64}",r[key]) for key in ("entry_sha256","original_sha256","modified_sha256")), "invalid receipt digest")

def seal(root, scratch, dest):
    rows = plan(root/"verification/mutation-owners.tsv")
    receipts = {p.stem:json.loads(p.read_bytes()) for p in (scratch/"receipts").glob("*.json")}
    validate_records(root,rows,receipts)
    dest.parent.mkdir(parents=True,exist_ok=True)
    # Only publish after every existing diagnostic assertion completed.
    tmp=scratch/"complete.json"
    tmp.write_text(json.dumps({"scope":"global verifier-negative suite only; individual target negatives are separate",
                               "cases":receipts}, sort_keys=True, indent=2)+"\n")
    tmp.replace(dest)
    print(f"PASS global mutation owner receipts: {len(rows)} exact compiler entry/input pairs, real nonzero proof verdicts, no emitted objects")


if __name__ == "__main__":
    mode=sys.argv[1];root=Path.cwd().resolve();scratch=Path(sys.argv[2]).absolute()
    if mode=="run":
        sys.exit(run(root,scratch,sys.argv[3],sys.argv[4:]))
    if mode=="seal":
        seal(root,scratch,Path(sys.argv[3]))
    else:
        raise SystemExit("expected run/seal")
