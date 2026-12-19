#!/usr/bin/env python3
"""Manifest and compare GNU readelf-observable libc ABI, not behavioral equivalence."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

SCHEMA = 1
SYMBOL_ROW = re.compile(
    r"^\s*\d+:\s+[0-9a-fA-F]+\s+(\d+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(.+?)\s*$"
)
VERSION_INDEX = re.compile(r"\s+\(\d+\)$")
PUBLIC_BINDINGS = {"GLOBAL", "WEAK", "UNIQUE"}
PUBLIC_VIS = {"DEFAULT", "PROTECTED"}
DATA_TYPES = {"OBJECT", "TLS", "COMMON"}
EXPECTED_HEADER = ("ELF64", "2's complement, little endian", "Advanced Micro Devices X86-64")


def readelf(tool: str, *args: str) -> str:
    return subprocess.run(
        [tool, *args], check=True, text=True, stdout=subprocess.PIPE,
        env={**os.environ, "LC_ALL": "C"},
    ).stdout


def sha256(path: Path) -> str:
    dig = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            dig.update(chunk)
    return dig.hexdigest()


def parse_headers(raw: str, kind: str) -> int:
    headers = raw.split("ELF Header:")[1:]
    if not headers:
        raise ValueError(f"{kind}: no ELF headers")
    target_type = "REL" if kind == "static" else "DYN"
    for header in headers:
        fields = dict(
            line.strip().split(":", 1) for line in header.splitlines()
            if line.strip().startswith(("Class:", "Data:", "Machine:", "Type:"))
        )
        actual = tuple(fields.get(k, "").strip() for k in ("Class", "Data", "Machine"))
        actual_type = fields.get("Type", "").strip().split()[:1]
        if actual != EXPECTED_HEADER or actual_type != [target_type]:
            raise ValueError(
                f"{kind}: expected Linux x86_64 {target_type}, observed {actual}, {actual_type}"
            )
    return len(headers)


def parse_symbols(raw: str) -> dict[str, list[list[str | int | None]]]:
    result: dict[str, set[tuple[str, str, str, str, int | None]]] = {}
    for line in raw.splitlines():
        row = SYMBOL_ROW.match(line)
        if not row:
            continue
        size, typ, bind, vis, ndx, name = row.groups()
        if ndx in {"UND", "UNDEF"} or bind not in PUBLIC_BINDINGS or vis not in PUBLIC_VIS:
            continue
        name = VERSION_INDEX.sub("", name)
        # Unlike ordinary section numbers these locations encode storage semantics.
        section = ndx if ndx in {"ABS", "COM"} else "section"
        sig = (typ, bind, vis, section, int(size) if typ in DATA_TYPES else None)
        result.setdefault(name, set()).add(sig)
    return {name: [list(s) for s in sorted(sigs)] for name, sigs in sorted(result.items())}


def extract(tool: str, kind: str, path: Path) -> dict:
    path = path.resolve(strict=True)
    if kind == "static":
        with path.open("rb") as f:
            if f.read(8) != b"!<arch>\n":
                raise ValueError("static: expected a regular ELF archive, not a thin archive or object")
    count = parse_headers(readelf(tool, "-hW", str(path)), kind)
    symbols = parse_symbols(readelf(tool, "-W", "--syms" if kind == "static" else "--dyn-syms", str(path)))
    if not symbols:
        raise ValueError(f"{kind}: no defined public symbols")
    out = {"artifact": path.name, "sha256": sha256(path), "elf_count": count, "symbols": symbols}
    if kind == "dynamic":
        tags = readelf(tool, "-dW", str(path))
        for tag in ("SONAME", "NEEDED"):
            out[tag.lower()] = re.findall(rf"\({tag}\)[^\n]*?\[([^\]\n]+)\]", tags)
    return out


def compare(base: dict, candidate: dict) -> dict:
    result = {}
    for kind, src in base["surfaces"].items():
        if kind not in candidate["surfaces"]:
            result[kind] = {"missing_artifact": True}
            continue
        ref, actual = src["symbols"], candidate["surfaces"][kind]["symbols"]
        result[kind] = {
            "reference_symbols": len(ref),
            "candidate_symbols": len(actual),
            "missing": sorted(ref.keys() - actual.keys()),
            "extra": sorted(actual.keys() - ref.keys()),
            "changed": {k: {"reference": ref[k], "candidate": actual[k]}
                        for k in sorted(ref.keys() & actual.keys()) if ref[k] != actual[k]},
        }
        for key in ("soname", "needed"):
            if key in src and src[key] != candidate["surfaces"][kind].get(key):
                result[kind].setdefault("dynamic_metadata_changed", {})[key] = {
                    "reference": src[key], "candidate": candidate["surfaces"][kind].get(key)
                }
    return result


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="mode", required=True)
    snap = sub.add_parser("manifest")
    snap.add_argument("--label", required=True, help="Provenance label; not independently verified")
    snap.add_argument("--static", type=Path)
    snap.add_argument("--dynamic", type=Path)
    snap.add_argument("--readelf", default="readelf")
    dif = sub.add_parser("compare")
    dif.add_argument("reference", type=Path)
    dif.add_argument("candidate", type=Path)
    dif.add_argument("--allow-extra", action="store_true", help="Do not fail for extra symbols only")
    args = p.parse_args()
    try:
        if args.mode == "manifest":
            surfaces = {kind: extract(args.readelf, kind, path)
                        for kind in ("static", "dynamic") if (path := getattr(args, kind))}
            if not surfaces:
                p.error("provide --static and/or --dynamic")
            out = {"schema": SCHEMA, "target": "linux-x86_64", "label": args.label, "surfaces": surfaces}
            status = 0
        else:
            base = json.loads(args.reference.read_text())
            cand = json.loads(args.candidate.read_text())
            for manifest in (base, cand):
                if manifest["schema"] != SCHEMA or manifest["target"] != "linux-x86_64":
                    raise ValueError("incompatible manifest schema or target")
            if not base["surfaces"]:
                raise ValueError("empty reference coverage")
            surfaces = compare(base, cand)
            equivalent = all(
                not (v.get("missing_artifact") or v.get("missing") or v.get("changed") or v.get("dynamic_metadata_changed") or
                     (v.get("extra") and not args.allow_extra)) for v in surfaces.values()
            )
            out = {"symbol_surface_pass": equivalent, "reference": base["label"],
                   "candidate": cand["label"], "surfaces": surfaces,
                   "candidate_only_surfaces": sorted(cand["surfaces"].keys() - base["surfaces"].keys())}
            status = 0 if equivalent else 1
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as ex:
        print(f"abi_surface: {ex}", file=sys.stderr)
        return 2
    print(json.dumps(out, ensure_ascii=False, indent=2))
    return status


if __name__ == "__main__":
    raise SystemExit(main())
