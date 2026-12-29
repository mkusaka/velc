#!/usr/bin/env python3
"""Write or check the ledger of trusted code in crates/.

usage: ledger.py            write docs/porting/trust-ledger.tsv and trust-summary.md
       ledger.py --check    fail if they, or the annotations, are out of date
       ledger.py --keys COMPONENT...    keys and digests for the annotation file

`src/` parses the Rust (cargo and the locked dependencies are needed). This
file decides which source belongs to which unit and target, names the unsafe
operations, and joins docs/porting/trust-annotations.tsv. README.md describes
the columns. Whatever cannot be decided here is `unknown`.
"""
import argparse
import collections
import functools
import itertools
import json
import os
import pathlib
import re
import subprocess
import sys

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[2]
LEDGER = "docs/porting/trust-ledger.tsv"
SUMMARY = "docs/porting/trust-summary.md"
NOTES = "docs/porting/trust-annotations.tsv"
CHECKS = "docs/porting/checks"
ARCHES = ("aarch64", "x86_64")
COLUMNS = ("location", "function", "component", "units", "arch", "context", "flags", "kind", "operations",
           "required safety condition", "stated in", "external input", "verus", "class", "provable", "basis", "confidence",
           "decided by", "checked by", "key")
NOTE_COLUMNS = ["key", "function digest", "class", "provable", "external input", "verus", "confidence", "decided by", "basis"]
CLASSES = ("A", "B", "C1", "C2", "D")
CHECK_COLUMNS = ["place", "tool", "check", "result", "note"]
RESULTS = ("ok", "found", "survived", "equal", "undecided", "not-executable")
PROVEN, PARTLY, MODEL, UNVERIFIED = "body proven", "partly", "model only", "unverified"
PROVABLE = ("verus", "other", "boundary", "unknown")
BODY, ASSUMED = "external_body trusted", "assumption trusted"
STATES = (PROVEN, PARTLY, MODEL, BODY, ASSUMED, UNVERIFIED)


class Stop(SystemExit):
    """An input that this program does not understand, or a stale file."""


# cfg

GHOST = ("verus_keep_ghost", "verus_keep_ghost_body", "verus_verify_core", "verus_only")
KNOWN = {'target_os="linux"': True, "unix": True, 'target_pointer_width="64"': True, 'target_endian="little"': True,
         'panic="abort"': True, "debug_assertions": False, "verus_no_vstd": False}
TOKEN = re.compile(r'\s*([A-Za-z_]\w*|"[^"]*"|[(),=])')


def parse(text):
    """A cfg predicate as nested tuples."""
    tokens, at = [], 0
    while at < len(text.rstrip()):
        m = TOKEN.match(text, at)
        if not m:
            raise Stop(f"cfg not understood: {text}")
        tokens.append(m[1])
        at = m.end()

    def one(i):
        name = tokens[i]
        if tokens[i + 1:i + 2] == ["("]:
            inner, i = [], i + 2
            while tokens[i] != ")":
                item, i = one(i)
                inner.append(item)
                if tokens[i] == ",":
                    i += 1
            if name not in ("all", "any", "not") or name == "not" and len(inner) != 1:
                raise Stop(f"cfg not understood: {text}")
            return (name, *inner), i + 1
        if tokens[i + 1:i + 2] == ["="]:
            return f"{name}={tokens[i + 2]}", i + 3
        return name, i + 1
    try:
        tree, end = one(0)
    except IndexError:
        end = -1
    if end != len(tokens):
        raise Stop(f"cfg not understood: {text}")
    return tree


def atoms(tree):
    return {tree} if isinstance(tree, str) else set().union(*map(atoms, tree[1:]))


def holds(tree, true):
    if isinstance(tree, str):
        return tree in true
    values = [holds(t, true) for t in tree[1:]]
    return {"all": all, "any": any, "not": lambda v: not v[0]}[tree[0]](values)


@functools.lru_cache(maxsize=None)
def contexts(predicates):
    """The least special context in which code is compiled, by target.

    Shipped code comes first, then what only the verifier, Kani or a test
    sees. The build flags velc_* are free; the smallest sets that will do are returned.
    """
    trees = [parse(p) for p in predicates]
    names = set().union(*map(atoms, trees)) if trees else set()
    fixed = {n for n, on in KNOWN.items() if on}
    free = {n for n in names if n.startswith("velc_")}
    special = {"ghost": set(GHOST), "kani": {"kani"}, "test": {"test"}}
    odd = {n for n in names if n not in KNOWN and n not in free and not n.startswith("target_arch=")
           and not any(n in s for s in special.values())}
    if odd:
        raise Stop(f"cfg not known: {sorted(odd)}")
    for size in range(4):
        for chosen in itertools.combinations(special, size):
            on = fixed.union(*(special[c] for c in chosen))
            found = {}
            for arch in ARCHES:
                for count in range(len(free) + 1):
                    fits = [flags for flags in itertools.combinations(sorted(free), count)
                            if all(holds(t, on | set(flags) | {f'target_arch="{arch}"'}) for t in trees)]
                    if fits:
                        found[arch] = tuple(fits)
                        break
            if found:
                return "+".join(chosen) or "shipped", found
    return "never", {}


# Units

def units():
    """Name, source and targets of everything that is compiled. The name of a crate that others import is that of its folder."""
    sys.path[:0] = [str(ROOT / "tools/aarch64"), str(ROOT / "verification"), str(ROOT / "tools")]
    import build
    import components
    import crates
    found = collections.defaultdict(set)
    for name, source, *_ in build.units(None):
        found[name, source].add("aarch64")
    found["core", "crates/velc-ffi/src/lib.rs"].add("x86_64")
    found["runtime", "crates/velc-rt/src/standalone.rs"].add("x86_64")
    for crate, name in components.STATIC.items():
        found[name, f"crates/velc-{crate}/src/standalone.rs"].add("x86_64")
    found["ldso", "crates/velc-ldso/src/standalone.rs"].add("x86_64")
    for crate in crates.graph():
        found[crate, f"crates/{crate}/src/lib.rs"] = set(ARCHES)
    return [(name, source, arches) for (name, source), arches in found.items()]


def scan(root, files, binary=None):
    if binary is None:
        manifest = pathlib.Path(__file__).with_name("Cargo.toml")
        # The settings of velc itself (.cargo, RUSTFLAGS) do not apply here.
        env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_BOOTSTRAP")}
        env.setdefault("CARGO_TARGET_DIR", str(ROOT / "target/ledger"))
        run = subprocess.run(["cargo", "build", "--quiet", "--locked", "--manifest-path", str(manifest)], env=env, cwd=ROOT)
        if run.returncode:
            raise Stop("the parser was not built")
        binary = pathlib.Path(env["CARGO_TARGET_DIR"]) / "debug/velc-ledger-scan"
    run = subprocess.run([str(binary), *files], cwd=root, text=True, stdout=subprocess.PIPE)
    if run.returncode:
        raise Stop("some files were not understood, so there is no ledger")
    return {d["file"]: d for d in map(json.loads, run.stdout.splitlines())}


@functools.cache
def exported(path):
    """The macros of a file that other crates can use."""
    return set(re.findall(r"#\[macro_export\]\s*macro_rules!\s*(\w+)", path.read_text())) if path.exists() else set()


def reach(facts, unit_list, root, imported=False):
    """For every file: unit, targets and the cfg on the way to it; and its names from #[path].

    A unit has the files that it compiles, and if asked also those that it imports: the root of a crate, the modules
    there that the unit names, and those that these name. A macro
    counts as its module. If it names anything else of the root, it gets all."""
    libraries = {pathlib.PurePath(source).parts[1].replace("-", "_"): source for name, source, _ in unit_list if name.startswith("velc-")}
    ways, mounted = collections.defaultdict(list), collections.defaultdict(set)

    def child(path, home, module, at, around, conditions, library):
        """A module of a file, for the list below."""
        place = os.path.join(str(pathlib.PurePath(path).parent) if at and not around else home, *around)
        if at:
            target = os.path.normpath(os.path.join(place, at))
            mounted[target].add(module)
            return target, os.path.dirname(target), conditions, library
        flat, deep = os.path.join(place, module + ".rs"), os.path.join(place, module, "mod.rs")
        target = next((t for t in (flat, deep) if t in facts), None)
        if target is None:
            raise Stop(f"{path}: module {module} was not found")
        return target, os.path.join(place, module), conditions, library

    for name, source, arches in unit_list:
        # Path, directory of its child modules, conditions, and the root of the imported crate that it is in.
        todo = [(source, str(pathlib.PurePath(source).parent), (), None)]
        # Of each crate that is imported: the modules of its root that nobody has named yet.
        waiting = {}
        # What the unit has of the modules inside those.
        inner = set()

        def once(item):
            """Two ways may lead to one of these."""
            if item[0] not in inner:
                inner.add(item[0])
                todo.append(item)

        while todo:
            path, home, cfg, library = todo.pop()
            if path not in facts:
                if not path.startswith("crates/"):
                    if not (root / path).exists():
                        raise Stop(f"{path} is missing")
                    continue  # harnesses under verification/
                raise Stop(f"{path} is used but was not read")
            fact = facts[path]
            cfg = (*cfg, *fact["cfg"])
            ways[path].append((name, arches, cfg))
            if imported:
                # By `use`, or by a whole path in the code.
                code = re.sub(r"//.*", "", (root / path).read_text()) if (root / path).exists() else ""
                paths = {full for _, full in fact["imports"]}
                if path == library:
                    # What the root only passes on counts for who names it.
                    paths, code = set(), re.sub(r"\buse\s[^;]*;", "", code)
                paths |= set(re.findall(r"(?<![\w:])\w+(?:::\w+)+", code))
                for full in sorted(paths):
                    first, *rest = full.split("::")
                    if first in libraries and libraries[first] != source:
                        asked, whole = libraries[first], not rest
                    elif library:
                        asked, rest, whole = library, full.split("::"), False
                    else:
                        continue
                    root_fact = facts[asked]
                    if asked not in waiting:
                        # One name can select a different file on each processor.
                        waiting[asked] = collections.defaultdict(list)
                        for m in root_fact["modules"]:
                            waiting[asked][m[0]].append(m)
                        todo.append((asked, str(pathlib.PurePath(asked).parent), cfg, asked))
                    children, passed = {m[0] for m in root_fact["modules"]}, dict(root_fact["imports"])
                    named, alone = set(), False
                    # From outside the first name counts. Inside, `super` may stand for the root, so any of them may be a module.
                    for name_ in rest if asked == library else rest[:1]:
                        way = passed.get(name_, "").split("::")
                        if name_ in children or way[0] not in children:
                            named |= {name_} & children
                            continue
                        # The root passes it on from a module, or it is a module inside of that one, which comes alone.
                        _, at, around, conditions = next(m for m in root_fact["modules"] if m[0] == way[0])
                        outer, home_, conditions, _ = child(asked, str(pathlib.PurePath(asked).parent), way[0], at, around, (*cfg, *conditions), asked)
                        inside = next((m for m in facts[outer]["modules"] if way[1:] == [m[0]]), None)
                        item = inside and child(outer, home_, inside[0], inside[1], inside[2], (*conditions, *inside[3]), asked)
                        if not item or not (root / item[0]).exists() or re.search(r"(?<![\w:])super::", (root / item[0]).read_text()):
                            named.add(way[0])  # It may need what is around it.
                        else:
                            alone = True
                            once(item)
                    if rest and not named and not alone:
                        # A macro is at the root wherever it stands.
                        base = str(pathlib.PurePath(asked).parent)
                        named = {m[0] for m in root_fact["modules"] if rest[0] in exported(root / child(asked, base, *m[:3], (), asked)[0])}
                    if whole or (asked != library and not named and not alone):
                        named = children
                    for module in sorted(named & set(waiting[asked])):
                        for _, at, around, conditions in waiting[asked].pop(module):
                            todo.append(child(asked, str(pathlib.PurePath(asked).parent), module, at, around, (*cfg, *conditions), asked))
            if path == library:
                continue  # Its modules come when they are named.
            here = str(pathlib.PurePath(path).parent)
            for module, at, around, conditions in fact["modules"]:
                item = child(path, home, module, at, around, (*cfg, *conditions), library)
                once(item) if library else todo.append(item)
            for at, conditions in fact["includes"]:
                todo.append((os.path.normpath(os.path.join(here, at)), home, (*cfg, *conditions), library))
    return ways, mounted


# Operations

COPY = "bulk copy"
POINTER = {
    **dict.fromkeys(("read", "read_volatile", "read_unaligned"), "raw read"),
    **dict.fromkeys(("write", "write_volatile", "write_unaligned", "replace", "swap", "drop_in_place"), "raw write"),
    **dict.fromkeys(("copy_from", "copy_from_nonoverlapping", "copy_to", "copy_to_nonoverlapping", "write_bytes"), COPY),
    **dict.fromkeys(("add", "sub", "offset", "offset_from", "offset_from_unsigned", "byte_add", "byte_sub", "byte_offset",
                     "byte_offset_from"), "ptr arithmetic"),
    **dict.fromkeys(("as_ref", "as_mut", "as_uninit_ref", "as_ref_unchecked", "as_mut_unchecked"), "raw deref"),
}
UNCHECKED = {
    **dict.fromkeys(("get_unchecked", "get_unchecked_mut", "split_at_unchecked"), "unchecked index"),
    **dict.fromkeys(("unwrap_unchecked", "to_int_unchecked"), "unchecked value"),
    **dict.fromkeys(("assume_init", "assume_init_ref", "assume_init_mut", "assume_init_read", "assume_init_drop"), "assume init"),
}
FUNCTIONS = {
    **{f"ptr::{n}": k for n, k in POINTER.items() if k in ("raw read", "raw write")},
    **dict.fromkeys(("ptr::copy", "ptr::copy_nonoverlapping", "ptr::write_bytes", "ptr::swap_nonoverlapping"), COPY),
    **dict.fromkeys(("slice::from_raw_parts", "slice::from_raw_parts_mut", "from_raw_parts", "from_raw_parts_mut"), "slice from raw"),
    **dict.fromkeys(("CStr::from_ptr",), "C string from raw"),
    **dict.fromkeys(("CStr::from_bytes_with_nul_unchecked", "str::from_utf8_unchecked", "from_utf8_unchecked", "char::from_u32_unchecked",
                     "NonNull::new_unchecked", "hint::unreachable_unchecked", "unreachable_unchecked", "hint::assert_unchecked"), "unchecked value"),
    **dict.fromkeys(("mem::transmute", "transmute", "mem::transmute_copy", "mem::zeroed", "zeroed"), "transmute"),
}
FUNCTIONS.update({n.split("::")[1]: k for n, k in list(FUNCTIONS.items())
                  if n.startswith("ptr::") and n.count("_") >= 1})
# Unsafe functions of core for which the pinned vstd has a contract with
# `requires` (std_specs/ptr.rs, slice.rs and result.rs).
SPECIFIED = ("NonNull::new_unchecked", "get_unchecked", "get_unchecked_mut", "unwrap_unchecked")
INTRINSIC = re.compile(r"_mm\d*_\w+|_xgetbv|__cpuid\w*|_rdtsc|v[a-z]+q?_(?:lane_|laneq_|n_|high_)?[usfp](?:8|16|32|64|128)\w*")


# What an annotation says of a place that only passes a system call on. A longer text names something else as well.
KERNEL = "boundary: kernel"
SYSCALL = re.compile(r"asm (?:syscall|svc)|C symbol __velc_syscall_cp\b")


def keys(facts):
    """The key of each row, by file and number. Equal places are counted, so that each has its own."""
    found, seen = {}, collections.Counter()
    for path in sorted(facts):
        for i, row in enumerate(facts[path]["rows"]):
            key = f"{path}:{row['path'] or '-'}:{row['kind']}:{row['digest']}"
            seen[key] += 1
            found[path, i] = key + (f"~{seen[key]}" if seen[key] > 1 else "")
    return found


def judged(facts, notes):
    """Internal unsafe functions without an unsafe block, such as one that runs what it is given, of which somebody has
    read that they only pass a system call on. The annotation of the contract has to fit the function as it is."""
    said = set()
    for line in notes.splitlines()[1:]:
        note = dict(zip(NOTE_COLUMNS, line.split("\t")))
        if note.get("provable") == KERNEL:
            said.add((note["key"], note["function digest"]))
    found, names = set(), keys(facts)
    for path, fact in facts.items():
        inside = collections.defaultdict(list)
        for i, row in enumerate(fact["rows"]):
            if row["function"] is not None:
                inside[row["function"]].append((row["kind"], (names[path, i], fact["functions"][row["function"]]["digest"]) in said))
        found |= {(path, index) for index, places in inside.items() if places == [("unsafe-fn", True)]}
    return found


class Names:
    """The definitions that one file can mean, taken from the units it is in."""

    def __init__(self, facts, ways, mounted, notes=""):
        self.facts, self.ways, self.mounted, self.cache = facts, ways, mounted, {}
        members = collections.defaultdict(set)
        for path, all_ways in ways.items():
            for unit, *_ in all_ways:
                members[unit].add(path)
        self.members = members
        self.owner = {}
        for path in sorted(facts):
            component = path.split("/")[1].removeprefix("velc-")
            for symbol in facts[path]["symbols"]:
                self.owner.setdefault(symbol, component)
        # Assembly may only have the default of a hook.
        for path in sorted(facts, reverse=True):
            for g in facts[path]["functions"]:
                if g["exported"] and g["name"] in facts[path]["symbols"]:
                    self.owner[g["name"]] = path.split("/")[1].removeprefix("velc-")
        # Symbols that are defined by safe Rust functions of numbers only, not
        # by an alias or assembly.
        kinds = collections.defaultdict(set)
        for fact in facts.values():
            for symbol in fact["symbols"]:
                kinds[symbol] |= {g["unsafe"] or not g["plain"] for g in fact["functions"] if g["exported"] and g["name"] == symbol} or {None}
        self.safe = {symbol for symbol, found in kinds.items() if found == {False}}
        # Unsafe functions that only make the system call which they are given: all that their unsafe blocks do is a
        # system call, or a call of such a function. If a file has several of one name, for each target or so, all of
        # them have to.
        self.kernel, passing = set(), judged(facts, notes)
        blocks = {}
        for path, fact in facts.items():
            for row in fact["rows"]:
                if row["kind"] == "unsafe-block" and row["function"] is not None:
                    g = fact["functions"][row["function"]]
                    if g["unsafe"] and not g["exported"]:
                        blocks.setdefault((path, row["function"]), []).append(row)
        by_name = collections.defaultdict(set)
        for path, fact in facts.items():
            for index, g in enumerate(fact["functions"]):
                by_name[path, g["path"]].add((path, index))
        while True:
            passing |= {(path, index) for (path, index), rows in blocks.items()
                        if all(SYSCALL.match(text) or reason == "system call" for row in rows for text, _, reason in operations(row, path, self)[0])}
            kernel = {name for name, all_ in by_name.items() if all_ <= passing}
            if kernel == self.kernel:
                break
            self.kernel = kernel

    def of(self, path):
        units, own = {unit for unit, *_ in self.ways.get(path, ())}, pathlib.PurePath(path).parts[1]
        # A crate is compiled alone: it does not see the units that import it.
        units = {own} if own in units else units
        near = frozenset(p for unit in units for p in self.members[unit]) or frozenset([path])
        if near not in self.cache:
            table = {"fn": collections.defaultdict(list), "static": set(), "extern": set(), "union": set(), "field": collections.defaultdict(set)}
            for p in sorted(near):
                f = self.facts[p]
                for g in f["functions"]:
                    table["fn"][g["name"]].append((p, g))
                table["static"].update(f["statics"])
                table["extern"].update(f["externs"])
                table["union"].update(f["unions"])
                for name, raw in f["fields"]:
                    table["field"][name].add(raw)
            self.cache[near] = table
        return self.cache[near]

    def function(self, path, name):
        """`True`, `False` or None if the definitions disagree; and what they have in common."""
        table = self.of(path)["fn"]
        plain = lambda name: [re.sub(r"<.*", "", p) for p in name.split("::")]
        parts, imported = plain(name), None
        if len(parts) == 1 and not any(p == path for p, _ in table.get(parts[0], [])):
            paths = {full for short, full in self.facts[path]["imports"] if short == parts[0]}
            if len(paths) == 1:
                imported = plain(paths.pop())
                parts = imported
        found = table.get(parts[-1], [])
        qualifier = parts[-2] if len(parts) > 1 else None
        if qualifier and qualifier not in ("self", "super", "crate", "Self"):
            exact = [(p, g) for p, g in found if f"::{g['path']}".endswith(f"::{qualifier}::{parts[-1]}")
                     or pathlib.PurePath(p).stem == qualifier or qualifier in self.mounted[p] or pathlib.PurePath(p).parent.name == qualifier
                     or len(parts) == 2 and p.split('/')[1].replace('-', '_') == qualifier]
            # A locally defined type can share its name with an unrelated
            # type in a sibling module. In particular, a spec method there
            # says nothing about the preconditions of an executable call.
            local = [(p, g) for p, g in exact if p == path and g["path"] == "::".join(parts)]
            if len(parts) == 2 and local and not any(alias == qualifier or alias == "*" and
                    full.split("::")[0] not in ("vstd", "core", "std") for alias, full in self.facts[path]["imports"]):
                exact = local
            # A qualified name that nothing here fits is one of core. An import
            # can also name a module that only exports the function again.
            found = found if imported and not exact and imported[0] != "core" else exact
        else:
            found = [(p, g) for p, g in found if p == path] or found
        if len(parts) > 1 and parts[0].startswith("velc_"):
            found = [(p, g) for p, g in found if p.split('/')[1].replace('-', '_') == parts[0]]
        kinds = {g["unsafe"] for _, g in found}
        if not found:
            return None, None
        symbols = {g["symbol"] for _, g in found}
        return (None if len(kinds) != 1 else kinds.pop()), {
            "target": found[0] if len(found) == 1 else None,
            "symbol": symbols.pop() if len(symbols) == 1 else "",
            "kernel": all((p, g["path"]) in self.kernel for p, g in found),
            "requires": all(g["requires"] for _, g in found), "verus": all(g["verus"] for _, g in found)}


def pointer(value, table):
    """raw, ref or unknown; origin; moved."""
    kind, origin, moved = value
    if not kind and origin.startswith("field:") and table["field"].get(origin[6:]) == {True}:
        kind = "raw"
    if not kind and origin.startswith("call:"):
        found = table["fn"].get(origin[5:], [])
        if found and all(g["raw"] for _, g in found):
            kind = "raw"
    if origin == "call:__errno_location" and not moved:
        return kind, "errno", moved
    return kind, origin.split(":")[0], moved


def operations(row, path, names, forwarded=False):
    """[(description, class or None, reason)], certain ones only if there are any."""
    table = names.of(path)
    sure, weak, calls = [], [], []
    for what, name, values in row["ops"]:
        on = [pointer(v, table) for v in values]
        if forwarded:
            on = [(k, 'c' if o == 'param' else o, m) for k, o, m in on]
        kind, origin, moved = on[0] if on else ("", "", False)
        if what == "asm":
            sure.append((f"asm {name}".strip(), "D", "assembly"))
        elif what in ("deref", "place"):
            text = "raw deref" if what == "deref" else "address of a raw place"
            (sure if kind == "raw" else weak).append((text, *judge(origin, moved)))
        elif what == "name":
            if name in table["static"]:
                sure.append((f"static mut {name}", "C1", "shared mutable static"))
            elif name in table["extern"]:
                sure.append((f"extern static {name}", None, ""))
        elif what == "member":
            if name in table["union"]:
                (weak if name in table["field"] else sure).append(("union read", None, ""))
        elif what == "pointer call":
            # A name in scope is mostly a closure, which is safe to call.
            if kind != "safe":
                (sure if kind == "fn" else weak).append(
                    ("call through a pointer", *(("D", "function from the C caller") if origin == "c" else (None, ""))))
        elif what == "macro":
            weak.append((f"macro {name}!", None, ""))
        elif what == "unparsed":
            sure.append(("not parsed", None, ""))
        elif what == "method":
            own, definition = names.function(path, name)
            if name in UNCHECKED:
                text = UNCHECKED[name]
                sure.append((text, "A" if text == "unchecked index" else None, "index without a check"))
            elif name in POINTER and kind == "raw":
                text = POINTER[name]
                sure.append((text, *judge(origin, moved or text == "ptr arithmetic" or text == COPY)))
            elif name in POINTER and kind != "ref":
                weak.append((POINTER[name], *judge(origin, moved)))
                if own:
                    weak.append((f"unsafe fn {name}", None, ""))
            elif definition and own is not False:
                (sure if own and kind != "raw" else weak).append((f"unsafe fn {name}", None, ""))
            elif forwarded and not definition:
                weak.append((f"method {name}", None, ""))
        elif what == "call":
            parts = name.split("::")
            short = "::".join(re.sub(r"<.*", "", p) for p in parts[-2:])
            own, definition = names.function(path, name)
            if definition:
                if symbol := definition["symbol"]:
                    owner = names.owner.get(symbol)
                    judged = (("D", "system call") if symbol == "__velc_syscall_cp" else
                              ("B", "a safe function of velc; only its declaration makes the call unsafe") if symbol in names.safe else (None, ""))
                    sure.append((f"C symbol {symbol}" + (f" ({owner})" if owner else ""), *judged))
                elif own:
                    sure.append((f"unsafe fn {name}", *(("D", "system call") if definition["kernel"] else (None, ""))))
                elif own is None:
                    weak.append((f"unsafe fn {name}", None, ""))
            elif short in FUNCTIONS:
                text = FUNCTIONS[short]
                raws = [v for v in on if v[0] == "raw"] or on[:1]
                origins = {v[1] for v in raws}
                length = text in ("slice from raw", COPY)
                sure.append((text, *(judge(origins.pop(), length or any(v[2] for v in raws)) if len(origins) == 1 else (None, ""))))
            elif INTRINSIC.fullmatch(parts[-1]):
                sure.append(("cpu intrinsic", None, ""))
            elif parts[-1].endswith("from_ptr"):
                sure.append((f"{short}", None, ""))
            elif parts[0] not in ("Ghost", "Tracked"):
                calls.append((f"call {name}", None, ""))
    # A known pointer access must not hide a second, unresolved obligation.
    if forwarded and (weak or calls):
        return sure, True
    # What is left is a name that a macro makes, or a parameter of one.
    weak = weak or calls
    # rustc accepts no unsafe block without an unsafe operation, so a single
    # candidate is the operation.
    if not sure and len({w[0] for w in weak}) == 1:
        return weak, False
    if not sure and row["kind"] == "unsafe-block":
        return [(t + "?", None, "") for t, *_ in weak] or [("unknown", None, "")], True
    return sure, bool([w for w in weak if w[0] not in {s[0] for s in sure}]) and not sure


def judge(origin, moved):
    """Class of an access through a pointer, by the origin of the pointer."""
    if origin == "errno":
        return "B", "errno of the calling thread, which the runtime owns"
    if origin == "c":
        return ("A+D", "offset or length on a pointer from the C caller") if moved else ("D", "pointer from the C caller")
    return None, ""


# Rows

def stated(row, path, names):
    """Whether Verus was told the preconditions of all that an unsafe block does.

    An unsafe function without `requires` can be called from verified code: its
    safety condition is then only text, and the proof says nothing about it.
    """
    called = False
    for what, name, _ in row["ops"]:
        if what in ("call", "method"):
            own, definition = names.function(path, name)
            if any(f"::{name}".endswith(f"::{known}") for known in SPECIFIED) and own is None and not definition:
                called = True
            if definition and own is not False:
                if not definition["requires"] or not definition["verus"]:
                    return False
                called = True
    return called


def status(row, functions, assumed, path, names):
    kind = row["kind"]
    f = functions[row["function"]] if row["function"] is not None else None
    if kind in ("external-body", "external-spec"):
        return BODY
    if kind in ("assume", "admit", "axiom", "assume-specification", "unchecked-attribute"):
        return ASSUMED
    if f and f["verus"]:
        if f["trusted"]:
            return BODY
        if kind in ("tracked-assume-new", "assume-new", "ghost-assume-new"):
            return ASSUMED
        if row["function"] in assumed or row["kind"] == "unsafe-fn" and not f["requires"] or \
                row["kind"] == "unsafe-block" and not stated(row, path, names):
            return PARTLY
        return PROVEN
    return UNVERIFIED


CALLERS = "contract of an internal function; its callers decide"


def classify(row, function, ops, weak):
    """Class, reason and confidence. Nothing here looks at a proof result."""
    kind = row["kind"]
    if kind in ("asm", "global-asm", "naked-asm"):
        return "D", "assembly", "high"
    if kind == "unsafe-extern":
        return "D", "declaration of C symbols", "high"
    if kind == "unsafe-impl":
        return "C1", "claims that a type may be shared", "high"
    if kind == "unchecked-attribute":
        return "D", "a name or a section for the linker, which Verus passes over", "high"
    if kind == "no-decreases":
        return "C2", "termination is not proven", "high"
    if kind == "unsafe-fn":
        if function["exported"]:
            return "D", "contract of the C caller", "high"
        return "unknown", CALLERS, "-"
    if kind in ("unsafe-block", "external-body") and ops and not weak:
        found = {c for _, c, _ in ops}
        reasons = "; ".join(dict.fromkeys(r for *_, r in ops if r))
        if None not in found:
            classes = {c for f in found for c in f.split("+")}
            return "+".join(sorted(classes)), reasons, "high" if classes == {"D"} and reasons == "assembly" else "medium"
        if reasons:
            return "unknown", "in part: " + reasons, "-"
    return "unknown", "no rule of the tool fits", "-"


def provable(row, function, state, kind_class, reasons):
    """Whether a proof is possible at all, from the kind of operation; and why.

    That something is not proven is no reason here. If a place holds several
    facts, one that Verus can prove decides.
    """
    kind, classes = row["kind"], kind_class.split("+")
    if reasons == 'unchanged contract from the C caller' or kind == "unsafe-fn" and function["exported"]:
        return "boundary: C caller, who has to keep this contract"
    if state == PROVEN and kind in ("unsafe-block", "unsafe-fn"):
        return "verus: proven here"
    if kind in ("asm", "global-asm", "naked-asm"):
        return "boundary: processor or kernel; assembly is outside Rust"
    if kind == "unchecked-attribute":
        return "boundary: linker"
    if kind == "unsafe-extern":
        return "other: comparison of the declaration with the definition"
    if kind in ("unsafe-block", "external-body"):
        if "A" in classes:
            return "verus: an index or length, under `requires` for the pointer"
        if "B" in classes:
            return "verus: a contract of the called code of velc states it"
        if kind_class == "D" and reasons == "assembly":
            return "boundary: processor or kernel; assembly is outside Rust"
        if kind_class == "D" and reasons and all(r.endswith("from the C caller") for r in reasons.split("; ")):
            return "boundary: C caller, who gave the pointer"
        if kind_class == "D" and reasons and set(reasons.split("; ")) <= {"assembly", "system call"}:
            return KERNEL if reasons == "system call" else "boundary: processor or kernel; assembly is outside Rust"
    return "unknown"


def short(text, limit=240):
    text = " ".join(text.encode("ascii", "replace").decode().split())
    return text if len(text) <= limit else text[:limit - 3].rstrip() + "..."


# velc-base/src/contracts.rs: an entry is a macro that calls the macro whose name it is given.
HANDED = {"linked": "declare", "defined": "compare"}


def expansions(facts):
    """Where each macro is used, under which conditions."""
    uses = collections.defaultdict(list)
    for path, fact in facts.items():
        # With another name in the source, the rows of an entry would belong to no unit.
        if "linked" in fact["macros"] and (lost := {*HANDED, *HANDED.values()} - set(fact["macros"])):
            raise SystemExit(f"{path}: no macro {' '.join(sorted(lost))}, which HANDED names")
    for path, fact in facts.items():
        for name, around, cfg in fact["uses"]:
            uses[name].append((path, around, cfg))
            if name in HANDED:
                uses[HANDED[name]].append((path, around, cfg))
    return uses


def ledger(facts, unit_list, root=ROOT, notes=""):
    """The rows. `notes` is the text of the annotations, of which only `judged` makes use here; see annotate."""
    ways, mounted = reach(facts, unit_list, root)
    seen, shown = reach(facts, unit_list, root, imported=True)
    names, uses = Names(facts, seen, shown, notes), expansions(facts)
    key = keys(facts)

    # Splitting an entry leaves its parameter accesses in a Rust function.
    # Only an unchanged argument list and the same stated contract carry the
    # C boundary across that call. Do not mark the Rust function exported.
    entries = {}
    for path, fact in facts.items():
        for row in fact['rows']:
            if row['kind'] != 'unsafe-block' or row['function'] is None:
                continue
            entry = fact['functions'][row['function']]
            if not (entry['exported'] and entry['unsafe'] and entry['forwards'] and entry['condition']
                    and entry['formals'] and not entry['trusted']):
                continue
            calls = [name for what, name, _ in row['ops'] if what == 'call']
            if len(calls) != 1:
                continue
            unsafe, definition = names.function(path, calls[0])
            if unsafe and definition['target']:
                source, target = definition['target']
                if (target['exported'] or target['symbol'] or target['trusted'] or target['ghost']
                        or target['formals'] != entry['formals'] or target['condition'] != entry['condition']
                        or target['requires'] != entry['requires']):
                    continue
                entries[path, row['function']] = (source, facts[source]['functions'].index(target))
    forwarded = set(entries.values())

    def places(path, cfg, macro, depth=0):
        """(unit, targets, all cfg) of every way in which code is compiled."""
        found = [(unit, arches, (*way, *cfg)) for unit, arches, way in ways.get(path, ())]
        if not macro or depth > 4:
            return found
        near = {unit for unit, *_ in found}
        if macro in exported(root / path):
            # A unit that imports the crate can use it too.
            near |= {unit for unit, *_ in seen.get(path, ())}
        result = []
        for user, around, conditions in uses[macro]:
            # Another file that uses the name may have a macro of its own.
            if around == macro or user != path and macro in facts[user]["macros"]:
                continue
            result += [(unit, arches, (*full, *cfg)) for unit, arches, full in places(user, conditions, around, depth + 1) if unit in near]
        return result

    rows = []
    for path in sorted(facts):
        fact = facts[path]
        assumed = {r["function"] for r in fact["rows"] if r["function"] is not None
                   and r["kind"] in ("assume", "admit", "tracked-assume-new", "assume-new")}
        for number, row in enumerate(fact["rows"]):
            best, rank = {}, ["shipped", "ghost", "kani", "test"]
            order = lambda c: (c.count("+"), rank.index(c.split("+")[0]))
            for unit, arches, cfg in dict.fromkeys((u, tuple(sorted(a)), c) for u, a, c in places(path, row["cfg"], row["macro"])):
                context, found = contexts(cfg)
                for arch in arches:
                    if arch in found:
                        best.setdefault(context, {}).setdefault(arch, {})[unit] = found[arch]
            context = min(best, key=order) if best else "unbuilt"
            found = best.get(context, {})
            if not best:
                found = {a: {} for a in contexts(tuple(row["cfg"]))[1]}
            arch = "common" if len(found) == 2 else next(iter(found), "none")
            all_units = sorted(set().union(*found.values())) if found else []
            shown = [u if all(u in found[a] for a in found) else f"{u}@" + "+".join(a for a in found if u in found[a]) for u in all_units]
            flags = {f for by_unit in found.values() for sets in by_unit.values() for f in sets}
            flags = "" if () in flags or not flags else " | ".join(sorted(" ".join(f) for f in flags))
            function = fact["functions"][row["function"]] if row["function"] is not None else None
            current = (path, row['function']) if function else None
            ops, weak = operations(row, path, names)
            target = entries.get(current) if row['kind'] == 'unsafe-block' and len(ops) == 1 else None
            counted = collections.Counter(t for t, *_ in ops)
            if row["kind"] == "unsafe-extern":
                listed = [n for w, n, _ in row["ops"] if w == "declares"]
                text = "declares " + short(" ".join(listed), 160)
            else:
                text = "; ".join(t if n == 1 else f"{t} x{n}" for t, n in counted.items())
            condition, source = row["condition"], row["source"]
            outer = row["inside"]
            while not condition and outer is not None:
                condition, outer = fact["rows"][outer]["condition"], fact["rows"][outer]["inside"]
                source = "SAFETY comment of the block around it" if condition else ""
            if not condition and function and function["condition"] and row["kind"] != "unsafe-fn":
                condition, source = function["condition"], "contract of the function around it"
            kind_class, basis, confidence = classify(row, function, ops, weak)
            state = status(row, fact["functions"], assumed, path, names)
            # Keep the ordinary judgement until annotations and every body row are available.
            proposal = None
            if current in forwarded and row['kind'] == 'unsafe-block':
                proposal = classify(row, function, *operations(row, path, names, forwarded=True))
            elif (function and function['exported'] and function['forwards'] and basis == 'system call'
                  and len(ops) == 1 and ops[0][0].startswith('unsafe fn ')):
                # The independent syscall rule must not bypass the thin-entry checks.
                proposal = (kind_class, basis, confidence)
                kind_class, basis, confidence = classify(row, function, [], True)
            elif target and kind_class == 'unknown':
                proposal = ('D', 'unchanged contract from the C caller', 'medium')
            if proposal:
                c, reason, level = proposal
                proposal = {'class': c, 'basis': reason, 'confidence': level,
                            'provable': provable(row, function, state, c, reason)}
            rows.append({
                "location": f"{path}:{row['line']}", "function": row["path"] or "-", "component": path.split("/")[1].removeprefix("velc-"),
                "units": " ".join(shown) or "-", "arch": arch, "context": context, "flags": flags, "kind": row["kind"],
                "operations": short(text), "required safety condition": short(condition), "stated in": source,
                "external input": "unknown", "verus": state, "class": kind_class, "provable": provable(row, function, state, kind_class, basis),
                "basis": basis, "confidence": confidence, "decided by": "machine", "checked by": "",
                "key": key[path, number], "_digest": function["digest"] if function else "-",
                "_function": current, "_target": target, "_proposal": proposal,
                "_arches": set(found), "_place": (path, row["line"], row["column"]), "_macro": row["macro"]})
    return rows


def annotate(rows, text):
    """Adds the judgements. A key or a digest that no longer fits is an error."""
    lines = [l.split("\t") for l in text.splitlines() if l and not l.startswith("#")]
    if not lines or lines[0] != NOTE_COLUMNS:
        raise Stop(f"{NOTES}: the first line must be: {' '.join(NOTE_COLUMNS)}")
    by_key, components, used, errors = {r["key"]: r for r in rows}, {r["component"] for r in rows}, set(), []
    reaches = {}
    for line in lines[1:]:
        if len(line) != len(NOTE_COLUMNS):
            errors.append(f"{line[0]}: {len(line)} columns")
            continue
        note = dict(zip(NOTE_COLUMNS, line))
        key = note["key"]
        if key in used:
            errors.append(f"{key}: twice")
            continue
        used.add(key)
        if key.startswith("component:"):
            if key[10:] not in components:
                errors.append(f"{key}: no such component")
            reaches[key[10:]] = note["external input"]
            continue
        row = by_key.get(key)
        if row is None:
            errors.append(f"{key}: stale, no such place")
            continue
        if note["function digest"] != row["_digest"]:
            errors.append(f"{key}: stale, its function changed (now {row['_digest']})")
            continue
        if note["class"] != "unknown" and any(c not in CLASSES for c in note["class"].split("+")):
            errors.append(f"{key}: class {note['class']}")
        value, _, why = note["provable"].partition(": ")
        if value not in PROVABLE or bool(why) == (value == "unknown"):
            errors.append(f"{key}: provable needs a value and a reason, not {note['provable']!r}")
        if note["decided by"] not in ("reading", "proof attempt"):
            errors.append(f"{key}: decided by {note['decided by']}")
        if note["confidence"] not in ("high", "medium", "low") or not note["basis"]:
            errors.append(f"{key}: needs a confidence and a basis")
        if note["verus"]:
            # Reading the source can find a model beside it, but not a proof.
            if note["verus"] != MODEL or row["verus"] != UNVERIFIED:
                errors.append(f"{key}: {note['verus']} cannot replace {row['verus']}")
            row["verus"] = note["verus"]
        for name in ("class", "provable", "confidence", "decided by", "basis"):
            row[name] = note[name]
        if note["external input"]:
            row["external input"] = note["external input"]
    if errors:
        raise Stop(f"{NOTES}:\n  " + "\n  ".join(errors))
    for row in rows:
        if row["external input"] == "unknown" and row["component"] in reaches:
            row["external input"] = f"component: {reaches[row['component']]}"


def contracts(rows):
    """An internal unsafe function asks its callers for what its body needs."""
    inside = collections.defaultdict(list)
    blocked = set()
    for row in rows:
        if row["kind"] in ("unsafe-block", "asm") and row["_function"]:
            inside[row["_function"]].append(row)
        elif row['kind'] != 'unsafe-fn' or (row['decided by'] != 'machine' and row['class'] == 'unknown'):
            blocked.add(row['_function'])

    # Accept the call and the parameter origins together, never over a reading.
    def proposed(r):
        return r['_proposal'] if r['_proposal'] and r['decided by'] == 'machine' else r

    for entry in rows:
        target = entry['_target']
        if not target or target in blocked or not inside[target]:
            continue
        needs = inside[target]
        if proposed(entry)['class'] == 'D' and all(proposed(r)['class'] != 'unknown' for r in needs):
            for r in [entry, *needs]:
                r.update(proposed(r))

    for row in rows:
        needs = inside[row["_function"]] if row["kind"] == "unsafe-fn" and row["basis"] == CALLERS else []
        if not needs or any(r["class"] == "unknown" for r in needs):
            continue
        row["class"] = "+".join(sorted({c for r in needs for c in r["class"].split("+")}))
        row["basis"], row["confidence"] = "what its body needs, whose places are all judged", "medium"
        ways = {r["provable"] for r in needs}
        if row["provable"] == "unknown" and len(ways) == 1:
            row["provable"] = ways.pop()
        elif row['provable'] == 'unknown' and row['class'] == 'D' and all(w.startswith('boundary:') for w in ways):
            reasons = (w.removeprefix('boundary: ') for w in sorted(ways))
            row['provable'] = 'boundary: ' + '; '.join(dict.fromkeys(r for w in reasons for r in w.split('; ')))


def place_of(row):
    return f"{row['_place'][0]}:{row['function']}"


def checks(rows, facts, files):
    """Joins what tests, fuzzing and mutation say about a function. None of it is a proof.

    `files` is {name: text} of docs/porting/checks. Returns the lines as dicts.
    """
    known = {f"{path}:{f['path']}" for path, fact in facts.items() for f in fact["functions"]}
    known.update(map(place_of, rows))
    found, seen, errors = [], set(), []
    for name, text in sorted(files.items()):
        lines = [l.split("\t") for l in text.splitlines() if l and not l.startswith("#")]
        if not lines or lines[0] != CHECK_COLUMNS:
            raise Stop(f"{CHECKS}/{name}: the first line must be: {' '.join(CHECK_COLUMNS)}")
        for line in lines[1:]:
            if len(line) != len(CHECK_COLUMNS):
                errors.append(f"{name}: {line[0]}: {len(line)} columns")
                continue
            check = dict(zip(CHECK_COLUMNS, line))
            place = check["place"]
            if place not in known:
                errors.append(f"{name}: {place}: no such function")
            if check["result"] not in RESULTS:
                errors.append(f"{name}: {place}: result {check['result']!r}")
            if not check["tool"] or not check["check"] and check["result"] != "not-executable":
                errors.append(f"{name}: {place}: needs a tool and a check")
            if check["result"] in ("found", "not-executable") and not check["note"]:
                errors.append(f"{name}: {place}: {check['result']} needs a note")
            if (same := tuple(line[:3])) in seen:
                errors.append(f"{name}: {place}: {check['tool']} {check['check']} twice")
            seen.add(same)
            found.append(check)
    if errors:
        raise Stop(f"{CHECKS}:\n  " + "\n  ".join(errors))
    by_place = collections.defaultdict(dict)
    for check in found:
        # What did not run has checked nothing.
        if check["result"] != "not-executable":
            by_place[check["place"]].setdefault((check["tool"], check["result"]), []).append(check["check"])
    for row in rows:
        parts = []
        for (tool, result), names in sorted(by_place.get(place_of(row), {}).items()):
            names = sorted(names)
            more = f" and {len(names) - 3} more" if len(names) > 3 else ""
            parts.append(f"{tool}: {', '.join(names[:3])}{more}" + ("" if result == "ok" else f" ({result})"))
        row["checked by"] = "; ".join(parts)
    return found


def check_table(rows, found):
    """Functions by tool and result; and the shipped rows in functions that a tool ran."""
    body = []
    for tool in sorted({c["tool"] for c in found}):
        mine = [c for c in found if c["tool"] == tool]
        ran = {c["place"] for c in mine if c["result"] != "not-executable"}
        near = sum(r["context"] == "shipped" and place_of(r) in ran for r in rows)
        body.append([tool, *(len({c["place"] for c in mine if c["result"] == v}) for v in RESULTS), len({c["place"] for c in mine}), near])
    return ("\n## Checks at run time\n\nFunctions in `docs/porting/checks/`, by tool. A check is evidence and no proof: nothing here is counted above. "
            "A function with several results counts under each.\n\n" +
            grid(["tool", *RESULTS, "functions", "shipped rows in functions that ran"], body))


def table(rows):
    return "\t".join(COLUMNS) + "\n" + "".join("\t".join(r[c] for c in COLUMNS) + "\n" for r in rows)


def grid(head, body):
    lines = [head, ["---"] + ["---:"] * (len(head) - 1), *body]
    return "\n".join("| " + " | ".join(map(str, l)) + " |" for l in lines) + "\n"


UNSAFE = ("unsafe-block", "unsafe-fn", "unsafe-impl", "unsafe-trait", "unsafe-extern")


def summary(rows, facts, ways):
    shipped = [r for r in rows if r["context"] == "shipped"]
    counted = [r for r in shipped if r["kind"] in UNSAFE]
    out = ["# Trusted code: counts\n\nMade by `tools/ledger/ledger.py` from [the ledger](trust-ledger.tsv); do not edit. "
           "A row is one place in the source, however many units include its file.\n"]
    out.append("## Rows by target\n\n`common` is compiled for both; the denominator of a target is its own rows and the common ones.\n")

    def lines(some, name):
        body = []
        for value in sorted({r[name] for r in some}):
            n = collections.Counter(r["arch"] for r in some if r[name] == value)
            body.append([value, n["common"], n["aarch64"], n["x86_64"], n["common"] + n["aarch64"], n["common"] + n["x86_64"]])
        n = collections.Counter(r["arch"] for r in some)
        body.append(["**all**", n["common"], n["aarch64"], n["x86_64"], n["common"] + n["aarch64"], n["common"] + n["x86_64"]])
        return body
    head = ["common", "only aarch64", "only x86_64", "aarch64", "x86_64"]
    out.append(grid(["shipped code, kind", *head], lines(shipped, "kind")))
    out.append(grid(["unsafe keyword only", *head], lines(counted, "kind")))
    rest = collections.Counter((r["context"], r["kind"]) for r in rows if r["context"] != "shipped")
    out.append("Not in a shipped object: " + ("; ".join(f"{c}, {k}: {n}" for (c, k), n in sorted(rest.items())) or "none") + ".\n")
    for arch in ARCHES:
        mine = [r for r in counted if arch in r["_arches"]]
        classes = sorted({r["class"] for r in counted}, key=lambda c: (c == "unknown", c))
        body = []
        for value in STATES:
            n = collections.Counter(r["class"] for r in mine if r["verus"] == value)
            body.append([value, *(n[c] for c in classes), sum(n.values())])
        n = collections.Counter(r["class"] for r in mine)
        body.append(["**all**", *(n[c] for c in classes), len(mine)])
        out.append(f"## {arch}: unsafe blocks, functions, implementations and extern blocks\n")
        out.append(grid(["Verus", *classes, "all"], body))
        body = []
        for value in PROVABLE:
            some = [r for r in mine if r["provable"].split(":")[0] == value]
            n = collections.Counter(r["verus"] for r in some)
            body.append([value, *(n[s] for s in STATES), len(some)])
        out.append("Whether a proof is possible, against what is proven:\n")
        out.append(grid(["provable", *STATES, "all"], body))
        todo = sum(r["provable"].startswith("verus") and r["verus"] != PROVEN for r in mine)
        out.append(f"Provable with Verus and not proven: {todo}.\n")
    n = collections.Counter(r["decided by"] for r in counted)
    missing = collections.Counter(r["kind"] for r in counted if not r["required safety condition"])
    out.append("## Quality of the ledger\n")
    out.append(f"Classes of shipped unsafe code: {n['machine']} by machine ({sum(r['class'] == 'unknown' for r in counted if r['decided by'] == 'machine')} of them unknown), "
               f"{n['reading']} by reading, {n['proof attempt']} after an attempted proof.\n")
    out.append("No safety condition is written: " + ", ".join(f"{k} {v}" for k, v in sorted(missing.items())) + ".\n")
    words = collections.Counter()
    for f in facts.values():
        words.update(f["keywords"])
    out.append("Every `unsafe` keyword in `crates/`: " + ", ".join(f"{k} {v}" for k, v in sorted(words.items())) + f"; {sum(words.values())} in all.\n")
    unbuilt = sorted(set(facts) - set(ways))
    out.append("Rust files in no unit: " + (", ".join(f"`{p}`" for p in unbuilt) or "none") + ".\n")
    return "\n".join(out)


def separate_assembly(root, facts):
    """Assembly files, and whether a global_asm! includes them."""
    included = set()
    for path, fact in facts.items():
        for row in fact["rows"]:
            for what, name, _ in row["ops"]:
                if what == "asm" and name.endswith(".S"):
                    included.update(os.path.normpath(os.path.join(os.path.dirname(path), n)) for n in name.split())
    every = sorted(str(p.relative_to(root)) for p in (root / "crates").rglob("*.S"))
    return [p for p in every if p not in included], len(every)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--keys", metavar="COMPONENT", nargs="+")
    parser.add_argument("--json", type=pathlib.Path, help="also write the rows for crosscheck.py")
    args = parser.parse_args()
    files = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "crates").rglob("*.rs"))
    facts = scan(ROOT, files)
    unit_list = units()
    notes = (ROOT / NOTES).read_text()
    rows = ledger(facts, unit_list, notes=notes)
    if args.keys:
        for r in rows:
            if r["component"] in args.keys:
                print("\t".join([r["key"], r["_digest"], r["class"], "", "", r["confidence"], r["location"], r["operations"]]))
        return 0
    annotate(rows, notes)
    contracts(rows)
    alone, every = separate_assembly(ROOT, facts)
    text = summary(rows, facts, reach(facts, unit_list, ROOT)[0])
    text += f"\nAssembly files: {every}. {every - len(alone)} are included by a `global_asm!` row. These are assembled alone and have no row: " + ", ".join(f"`{p}`" for p in alone) + ".\n"
    files = {p.name: p.read_text() for p in (ROOT / CHECKS).glob("*.tsv")}
    text += check_table(rows, checks(rows, facts, files))
    if args.json:
        args.json.write_text(json.dumps([{**{c: r[c] for c in COLUMNS}, "arches": sorted(r["_arches"]), "place": r["_place"], "macro": r["_macro"]} for r in rows]))
    stale = []
    for name, new in ((LEDGER, table(rows)), (SUMMARY, text)):
        path = ROOT / name
        if args.check:
            if not path.exists() or path.read_text() != new:
                stale.append(name)
        else:
            path.write_text(new)
    if stale:
        raise Stop(f"out of date: {', '.join(stale)}; run tools/ledger/ledger.py")
    print(f"{len(rows)} rows" + (" are up to date" if args.check else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
