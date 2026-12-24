#!/usr/bin/env python3
"""Compare the symbols of AArch64 velc objects with pinned musl's libc.a.

The denominator is every global or weak symbol that musl's archive defines
with default or protected visibility. Presence, binding, type, visibility and
the size of data objects are compared, then each group of musl names that
share one address. velc's core object is `core.o` from tools/aarch64/build.py;
the interpreter-only `loader.o` is not part of libc.a and is ignored.
"""
import argparse
import collections
import json
import pathlib
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
BIND = {0: "LOCAL", 1: "GLOBAL", 2: "WEAK", 10: "UNIQUE"}
TYPE = {0: "NOTYPE", 1: "OBJECT", 2: "FUNC", 3: "SECTION", 4: "FILE", 5: "COMMON", 6: "TLS", 10: "IFUNC"}
VISIBILITY = ("DEFAULT", "INTERNAL", "HIDDEN", "PROTECTED")
Symbol = collections.namedtuple("Symbol", "binding type visibility size place")


def members(path):
    """Yield (name, bytes) from a GNU ar archive."""
    data, at, names = path.read_bytes(), 8, b""
    if data[:8] != b"!<arch>\n":
        raise ValueError(f"{path}: not an archive")
    while at < len(data):
        head = data[at:at + 60]
        if head[58:60] != b"`\n":
            raise ValueError(f"{path}: bad member header at {at}")
        name, size = head[:16].rstrip(), int(head[48:58])
        body = data[at + 60:at + 60 + size]
        at += 60 + size + (size & 1)
        if name == b"//":
            names = body
        elif name not in (b"/", b"/SYM64/"):
            if name.startswith(b"/"):
                start = int(name[1:])
                name = names[start:names.index(b"\n", start)]
            yield name.rstrip(b"/").decode(), body


def symbols(member, data):
    """Return (defined, undefined) non-local symbols of one ELF64 object."""
    if data[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", data, 18)[0] != 183:
        raise ValueError(f"{member}: not a little-endian AArch64 ELF64 object")
    offset, = struct.unpack_from("<Q", data, 40)
    entry, count = struct.unpack_from("<HH", data, 58)
    if count == 0:  # Many sections: the count is in the first header.
        count, = struct.unpack_from("<Q", data, offset + 32)
    sections = [struct.unpack_from("<IIQQQQIIQQ", data, offset + i * entry) for i in range(count)]
    defined, undefined = {}, set()
    for section in sections:
        if section[1] != 2:
            continue
        strings = sections[section[6]][4]
        for at in range(section[4], section[4] + section[5], 24):
            name, info, other, index, value, size = struct.unpack_from("<IBBHQQ", data, at)
            if info >> 4 == 0 or name == 0:
                continue
            name = data[strings + name:data.index(b"\0", strings + name)].decode()
            if index == 0:
                undefined.add(name)
            else:
                defined[name] = Symbol(BIND[info >> 4], TYPE[info & 15], VISIBILITY[other & 3], size,
                                       (member, index, value))
    return defined, undefined


def collect(objects):
    out, undefined, conflicts = {}, set(), []
    for member, data in objects:
        defined, wanted = symbols(member, data)
        undefined |= wanted
        for name, symbol in defined.items():
            old = out.get(name)
            if old and old.binding == symbol.binding == "GLOBAL":
                conflicts.append([name, old.place[0], member])
            if not old or old.binding == "WEAK" and symbol.binding == "GLOBAL":
                out[name] = symbol
    return out, undefined - set(out), conflicts


def visible(table):
    return {n: s for n, s in table.items() if s.visibility in ("DEFAULT", "PROTECTED")}


def groups(table):
    places = collections.defaultdict(list)
    for name, symbol in table.items():
        places[symbol.place].append(name)
    return {tuple(sorted(names)) for names in places.values() if len(names) > 1}


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl libc.a")
    cli.add_argument("--objects", type=pathlib.Path, required=True, help="build.py output directory")
    cli.add_argument("--out", type=pathlib.Path, required=True)
    args = cli.parse_args()
    sys.path.insert(0, str(ROOT / "tools/aarch64"))
    sys.dont_write_bytecode = True
    import sdk
    units = sdk.units()
    built = [u for u in units if (args.objects / f"{u}.o").is_file()]
    musl_all, _, _ = collect(members(args.musl))
    velc_all, undefined, conflicts = collect(
        (f"{u}.o", (args.objects / f"{u}.o").read_bytes()) for u in built)
    musl, velc = visible(musl_all), visible(velc_all)
    native = set((ROOT / "abi/musl/static.txt").read_text().split())
    rows, aspects = [], collections.Counter()
    for name, want in sorted(musl.items()):
        have = velc.get(name)
        row = {"name": name, "musl": want[:4], "velc": have[:4] if have else None}
        if have is None:
            if name in velc_all:
                row |= status(["visibility"])
                row["velc"] = velc_all[name][:4]
            else:
                row |= {"status": "missing", "in_x86_64_velc": name in native}
        else:
            wrong = [f for f in ("binding", "type", "visibility") if getattr(want, f) != getattr(have, f)]
            if want.type in ("OBJECT", "TLS", "COMMON") and want.size != have.size:
                wrong.append("size")
            row |= status(wrong)
        aspects.update(row.get("aspects", []))
        rows.append(row)
    alias = []
    for names in sorted(groups(musl)):
        absent = [n for n in names if n not in velc]
        places = {velc[n].place for n in names if n in velc}
        alias.append({"names": names, "absent": absent,
                      "status": "different" if len(places) > 1 else "missing" if absent else "match"})
    merged = []
    for names in sorted(groups(velc)):
        known = [n for n in names if n in musl]
        if len({musl[n].place for n in known}) > 1:
            merged.append(known)
    extra = sorted(n for n in velc if n not in musl_all)
    exposed = sorted(n for n in velc if n in musl_all and n not in musl)
    counts = collections.Counter(r["status"] for r in rows)
    missing = [r for r in rows if r["status"] == "missing"]
    summary = {
        "units_built": len(built), "units": len(units), "units_missing": [u for u in units if u not in built],
        "denominator": len(musl), "counts": dict(counts), "different_aspects": dict(aspects),
        "missing_but_in_x86_64_velc": sum(r["in_x86_64_velc"] for r in missing),
        "missing_also_in_x86_64_velc": sum(not r["in_x86_64_velc"] for r in missing),
        "alias_denominator": len(alias), "alias_counts": dict(collections.Counter(a["status"] for a in alias)),
        "velc_only_merged_groups": len(merged),
        "extra": len(extra), "extra_not_reserved": len([n for n in extra if not n.startswith("_")]),
        "hidden_in_musl_but_visible": len(exposed),
        "undefined_in_archive": len(undefined), "duplicate_strong": len(conflicts),
    }
    args.out.write_text(json.dumps(
        {"summary": summary, "symbols": rows, "alias_groups": alias, "velc_only_merged_groups": merged,
         "extra": {n: velc[n][:4] for n in extra}, "hidden_in_musl_but_visible": exposed,
         "undefined_in_archive": sorted(undefined), "duplicate_strong": conflicts}, indent=1) + "\n")
    print(json.dumps(summary, indent=1))
    return bool(set(counts) - {"match"} or extra or exposed or conflicts or merged
                or any(a["status"] != "match" for a in alias))


def status(wrong):
    return {"status": "different", "aspects": wrong} if wrong else {"status": "match"}


if __name__ == "__main__":
    sys.exit(main())
