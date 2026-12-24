#!/usr/bin/env python3
"""Compare public .dynsym section/address equivalence; never compare ASLR addresses."""
from collections import defaultdict
from itertools import combinations
from pathlib import Path
import argparse
import hashlib
import json
import subprocess


def symbols(path):
    raw = subprocess.check_output(["readelf", "--dyn-syms", "-W", path], text=True)
    result = {}
    for line in raw.splitlines():
        f = line.split()
        if len(f) < 8 or not f[0].endswith(":") or not f[0][:-1].isdecimal():
            continue
        if f[4] not in ("WEAK", "GLOBAL", "UNIQUE") or f[5] not in ("DEFAULT", "PROTECTED"):
            continue
        if not f[6].isdecimal():
            continue  # No undefined/ABS/COMMON; this is a storage co-location check.
        name = f[7]  # readelf -W retains symbol-version suffix when present.
        if name in result:
            raise ValueError("duplicate exported name " + name)
        result[name] = (f[3], int(f[6]), int(f[1], 16))
    if not result:
        raise ValueError("missing public dynamic ELF storage symbols")
    return result


def pairs(image, common):
    groups = defaultdict(list)
    for name in sorted(common):
        groups[image[name]].append(name)
    return {pair for names in groups.values() for pair in combinations(names, 2)}


def compare(ref, candidate):
    common = ref.keys() & candidate.keys()
    required, observed = (pairs(image, common) for image in (ref, candidate))
    return {"common": len(common), "reference_pairs": len(required),
            "matching_reference_pairs": len(required & observed),
            "split_reference_pairs": sorted(required - observed),
            "additional_candidate_pairs": sorted(observed - required)}


def read_expected(path):
    entries = []
    for line in path.read_text().splitlines():
        if line.strip() and not line.lstrip().startswith("#"):
            row = tuple(line.split())
            if len(row) != 2 or row[0] >= row[1]:
                raise ValueError("invalid exception pair: " + line)
            entries.append(row)
    if len(set(entries)) != len(entries):
        raise ValueError("duplicate exception pair")
    return sorted(entries)


def enforce_additional(result, expected):
    if result["additional_candidate_pairs"] != expected:
        raise ValueError("unreviewed or resolved additional dynamic co-location: " +
                         str(sorted(set(result["additional_candidate_pairs"]) ^ set(expected))))


def enforce(result, expected):
    if result["split_reference_pairs"] != expected:
        raise ValueError("unreviewed split or resolved exception: " +
                         str(sorted(set(result["split_reference_pairs"]) ^ set(expected))))


def smoke():
    base = {"a": ("FUNC", 4, 0), "b": ("FUNC", 4, 0), "c": ("FUNC", 5, 0),
            "value": ("OBJECT", 4, 0), "absent": ("FUNC", 4, 0)}
    other = {k: (t, i + 9, v + 100) for k, (t, i, v) in base.items() if k != "absent"}
    assert compare(base, other) == {"common":4, "reference_pairs":1,
           "matching_reference_pairs":1, "split_reference_pairs":[], "additional_candidate_pairs":[]}
    other["b"] = other["c"]
    result = compare(base, other)
    assert result["split_reference_pairs"] == [("a", "b")]
    assert result["additional_candidate_pairs"] == [("b", "c")]
    try:
        enforce(result, [])
    except ValueError:
        pass
    else:
        raise AssertionError("accepted unexpected split")
    enforce(result, [("a", "b")])
    try:
        enforce_additional(result, [])
    except ValueError:
        pass
    else:
        raise AssertionError("accepted additional unreviewed co-location")
    enforce_additional(result, [("b", "c")])
    print("PASS actual-address equivalence controls: rebased addresses, section/kind, missing name, split and unexpected join")


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("paths", nargs="*", type=Path)
    args.add_argument("--self-test", action="store_true")
    args.add_argument("--reviewed-additions", type=Path, default=Path(__file__).resolve().parents[1]/"musl/coaddress-additional.txt")
    args.add_argument("--no-reference-splits", action="store_true")
    args.add_argument("--require-exact", action="store_true")
    a = args.parse_args()
    if a.self_test:
        smoke()
        return
    if len(a.paths) != 4:
        args.error("REFERENCE.so CANDIDATE.so EXPECTED-SPLITS OUTPUT.json required")
    ref, candidate, expected, output = a.paths
    result = compare(symbols(ref), symbols(candidate))
    enforce(result, [] if a.no_reference_splits else read_expected(expected))
    enforce_additional(result, read_expected(a.reviewed_additions))
    result.update(schema=1, reference_sha256=hashlib.sha256(ref.read_bytes()).hexdigest(),
                  candidate_sha256=hashlib.sha256(candidate.read_bytes()).hexdigest())
    output.write_text(json.dumps(result, indent=2) + "\n")
    print(f"public dynamic co-address: {result['matching_reference_pairs']}/{result['reference_pairs']} reference pairs match; "
          f"{len(result['split_reference_pairs'])} reviewed splits; {len(result['additional_candidate_pairs'])} additional candidate pairs")
    if a.require_exact and (result["split_reference_pairs"] or result["additional_candidate_pairs"]):
        raise SystemExit("not an exact dynamic co-address partition")


if __name__ == "__main__":
    main()
