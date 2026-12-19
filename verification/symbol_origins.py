"""ELF evidence for the entry point; not a machine proof of transitive calls."""
from collections import defaultdict
import re
import subprocess


def require(ok, message):
    if not ok:
        raise ValueError(message)


def elf(stage, *args):
    return subprocess.check_output(["readelf", "-W", *args], cwd=stage, text=True)


def definitions(text, default=None):
    """Read GNU readelf's symbol/member records, never undefined references."""
    origin = default
    rows = defaultdict(dict)
    for line in text.splitlines():
        if line.startswith("File: "):
            m = re.fullmatch(r"File: libvelc\.a\(([^/()]+\.o)\)", line)
            require(m, f"unknown archive member heading: {line}")
            origin = m[1]
            continue
        s = line.split()
        if (len(s) != 8 or not re.fullmatch(r"[0-9]+:", s[0]) or
                s[4] not in {"GLOBAL", "WEAK"} or s[5] not in {"DEFAULT", "PROTECTED"}
                or s[6] in {"UND", "ABS"}):
            continue
        require(origin is not None, "ELF definition before input heading")
        name = s[7]
        require(origin not in rows[name], f"duplicate ELF entry {origin}:{name}")
        rows[name][origin] = dict(address=int(s[1], 16), size=int(s[2]),
                                  type=s[3], binding=s[4], visibility=s[5])
    return rows


def mapped(text, wanted):
    """GNU ld -Map: require the symbol address lies in the identified input section."""
    rows = {}
    owner, first, extent = None, 0, 0
    section = re.compile(r"(?:^|\s)(0x[0-9a-fA-F]+)\s+(0x[0-9a-fA-F]+)\s+\S*?/(?:libvelc\.a\(([^/()]+\.o)\)|(entry\.o|loader\.o))\s*$")
    symbol = re.compile(r"^\s+(0x[0-9a-fA-F]+)\s+(\S+)\s*$")
    for line in text.splitlines():
        m = section.search(line)
        if m:
            first, extent, owner = int(m[1], 16), int(m[2], 16), m[3] or m[4]
            continue
        m = symbol.fullmatch(line)
        if m and m[2] in wanted:
            addr, name = int(m[1], 16), m[2]
            require(owner and first <= addr < first+extent, f"no containing linked input for {name}")
            require(name not in rows, f"duplicate map symbol {name}")
            rows[name] = (owner, addr)
        elif line.strip() and not m:
            owner = None
    return rows


def audit(stage, symbols, records):
    archive = definitions(elf(stage, "--syms", "libvelc.a"))
    inputs = {k: dict(v) for k, v in archive.items()}
    for obj in ["loader.o", "entry.o"]:
        for name, row in definitions(elf(stage, "--syms", obj), obj).items():
            inputs.setdefault(name, {}).update(row)
    dyn = definitions(elf(stage, "--dyn-syms", "libc.so"), "libc.so")
    wanted = {k for k, v in symbols.items() if "dynamic" in v["surfaces"]}
    placed = mapped((stage/"interpreter.map").read_text(), wanted)
    require(set(dyn) == wanted, f"dynamic surface differs: {sorted(set(dyn)^wanted)}")
    require(set(placed) == wanted, f"map misses defined names: {sorted(set(placed)^wanted)}")
    checked_object = {r["member"] or r["interpreter_object"]: k for k, r in records.items()}
    for name, row in symbols.items():
        objdefs = archive.get(name, {})
        require(bool(objdefs) == ("static" in row["surfaces"]), f"archive surface differs: {name}")
        chosen = None
        if name in dyn:
            chosen, addr = placed[name]
            require(chosen in inputs.get(name, {}), f"link map selected nondefining object: {name}")
            original = inputs[name][chosen]
            final = dyn[name]["libc.so"]
            require(addr == final["address"], f"final address mismatch: {name}")
            require(all(original[k] == final[k] for k in ("size","type","binding","visibility")),
                    f"final ELF metadata differs from defining object: {name}")
        actual = sorted(set(objdefs) | ({chosen} if chosen else set()))
        require(all(o in checked_object or o == "entry.o" for o in actual), f"unaccounted native entry: {name}")
        anchors = sorted({a.split("::")[0] for a in row["anchors"]})
        row["entry_origin"] = {"archive_members": sorted(objdefs), "interpreter_input": chosen,
                               "verified_object_owners": sorted({checked_object[o] for o in actual if o in checked_object}),
                               "anchor_crates": anchors}
    return placed
