#!/usr/bin/env python3
"""What each unit has, what it takes from others, and the cycles between units.

usage: map.py check DIR      check assignment.tsv and crates.tsv against the source and the unit objects in DIR
                             (Linux, readelf), and that the check refuses tables with planted errors
       map.py objects DIR    print the symbols of those objects, packed into one line
       map.py unpack LOG     find that line in LOG and write target/structure/symbols-ARCH.json
       map.py check          the same check with those files of both targets
       map.py                write units.tsv, edges.tsv, cycles.tsv and sizes.tsv from those files

The names, the calls and the state are those of the linked objects; the included files, the
declared names, the assembly and the lines are those of the source. Nothing here is a decision.
"""
import base64
import collections
import csv
import functools
import itertools
import json
import lzma
import pathlib
import platform
import re
import subprocess
import sys

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/porting/structure"
SYMBOLS = ROOT / "target/structure"
sys.path[:0] = [str(ROOT / "tools"), str(ROOT / "tools/ledger")]
from archive_check import X86_HOOKS

MARK = "velc-structure-symbols"
ARCHES = ("aarch64", "x86_64")
HEAP = "malloc calloc realloc reallocarray free aligned_alloc memalign posix_memalign valloc malloc_usable_size".split()
HEAP += [f"__velc_{n}" for n in HEAP]
# The linker makes these.
LINKER = re.compile(r"__(?:preinit|init|fini)_array_(?:start|end)|_GLOBAL_OFFSET_TABLE_|_DYNAMIC|__ehdr_start")
# What rustc and LLVM call without a call in the source.
IMPLIED = {"memcpy", "memmove", "memset", "memcmp", "bcmp", "strlen"}


def units():
    """All that still is a unit: not the crates that import each other."""
    import ledger
    return [u for u in ledger.units() if not u[0].startswith("velc-")]


def objects(where):
    """{unit: [[name, binding, visibility, type, size, section or None, writable]]} of this target; local names only if writable."""
    import ledger
    arch, found = platform.machine(), {}
    for unit, _, arches in ledger.units():
        if arch not in arches:
            continue
        # The object of a crate has the name of the crate in Rust.
        path = next((p for p in (where / f"{unit}.o", where / f"{ {'core': 'velc'}.get(unit, unit.replace('-', '_'))}.o") if p.exists()), None)
        if path is None:
            raise SystemExit(f"no object of {unit} in {where}")
        read = lambda *flags: subprocess.run(["readelf", *flags, path], check=True, text=True, capture_output=True).stdout
        sections = {}
        for m in re.finditer(r"^\s*\[\s*(\d+)\] (\S+)\s+\S+\s+\S+ \S+ \S+ \S+ +([A-Za-z]*) ", read("-SW"), re.M):
            sections[m[1]] = (m[2], "W" in m[3])
        rows = []
        for line in read("-Ws").splitlines():
            m = re.match(r"\s*\d+: \S+\s+(\S+)\s+(\w+)\s+(\w+)\s+(\w+)\s+(?:\[.*\]\s+)?(\w+)\s+(\S+)", line)
            if not m:
                continue
            size, kind, binding, visibility, index, name = int(m[1], 0), *m.groups()[1:]
            section, writable = sections.get(index, (None, False))
            if binding == "LOCAL" and not (writable and kind in ("OBJECT", "TLS") and not section.startswith(".data.rel.ro")):
                continue
            rows.append([name, binding, visibility, kind, size, section if index != "UND" else None,
                         writable and not section.startswith(".data.rel.ro")])
        found[unit] = rows
    return {arch: found}


def statics(path):
    """The statics that a file defines: not those of a foreign block."""
    return re.findall(r"(?<!')\bstatic (?:mut )?(\w+)\s*:", re.sub(r"extern \"C\"\s*\{[^}]*\}", "", code(path)))


def pack(where):
    (arch, found), = objects(where).items()
    text = json.dumps({"arch": arch, "units": found}, separators=(",", ":")).encode()
    print(MARK, base64.b64encode(lzma.compress(text)).decode())


def saved():
    return {a: json.loads((SYMBOLS / f"symbols-{a}.json").read_text()) for a in ARCHES}


def unpack(log):
    text = re.search(MARK + r" (\S+)", log.read_text(errors="replace"))[1]
    data = json.loads(lzma.decompress(base64.b64decode(text)))
    SYMBOLS.mkdir(parents=True, exist_ok=True)
    (SYMBOLS / f"symbols-{data['arch']}.json").write_text(json.dumps(data["units"], separators=(",", ":")) + "\n")


def path_of(symbol):
    """The path in the crate, of a name that rustc made; or the name itself."""
    at = re.match(r"_R[A-Za-z]*?C(?:s[0-9A-Za-z]*_)?(?=\d)", symbol)
    if not at:
        return symbol
    rest, parts = symbol[at.end():], []
    while m := re.match(r"(?:s[0-9A-Za-z]*_)?(\d+)_?", rest):
        n = int(m[1])
        parts.append(rest[m.end():m.end() + n])
        rest = rest[m.end() + n:]
    return "::".join(parts[1:])


def write(name, head, rows):
    OUT.mkdir(parents=True, exist_ok=True)
    text = "\n".join("\t".join(str(c) for c in row) for row in [head, *rows]) + "\n"
    (OUT / name).write_text(text)


def sources():
    """Of each unit: files, declared C names and assembly, from the source."""
    import ledger
    files = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "crates").rglob("*.rs"))
    facts = ledger.scan(ROOT, files)
    here = units()
    ways, _ = ledger.reach(facts, here, ROOT)
    arches, home, member = collections.defaultdict(set), {}, collections.defaultdict(set)
    for unit, source, on in here:
        arches[unit] |= on
        home[unit] = source.split("/")[1]
    for path, all_ways in ways.items():
        for unit, *_ in all_ways:
            member[unit].add(path)
    declared, assembly = collections.defaultdict(set), collections.defaultdict(int)
    for unit, paths in member.items():
        for path in paths:
            for row in facts[path]["rows"]:
                if row["kind"] == "unsafe-extern":
                    declared[unit] |= {op[1] for op in row["ops"] if op[0] == "declares"}
                if row["kind"] in ("global-asm", "naked-asm"):
                    assembly[unit] += 1
            for inside in re.findall(r"\blinked!\s*\{([^}]*)\}", (ROOT / path).read_text()):
                declared[unit] |= set(re.findall(r"\w+", inside))
    return arches, home, member, declared, assembly


def components(graph):
    """The strongly connected sets with more than one member (Tarjan)."""
    index, low, stack, on, found = {}, {}, [], set(), []

    def visit(v):
        index[v] = low[v] = len(index)
        stack.append(v)
        on.add(v)
        for w in sorted(graph.get(v, ())):
            if w not in index:
                visit(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            part = set()
            while True:
                w = stack.pop()
                on.discard(w)
                part.add(w)
                if w == v:
                    break
            if len(part) > 1:
                found.append(part)

    sys.setrecursionlimit(10000)
    for v in sorted(graph):
        if v not in index:
            visit(v)
    return found


def shortest_cycle(graph, nodes):
    """One of the shortest cycles in these nodes, or None."""
    best = None
    for start in sorted(nodes):
        before, line = {start: None}, collections.deque([start])
        while line:
            v = line.popleft()
            for w in sorted(graph.get(v, set()) & nodes):
                if w == start:
                    path = [v]
                    while before[path[-1]] is not None:
                        path.append(before[path[-1]])
                    if best is None or len(path) < len(best):
                        best = path[::-1]
                    line.clear()
                    break
                if w not in before:
                    before[w] = v
                    line.append(w)
    return best


def apart(graph, nodes):
    """Short cycles that share no edge. As many edges at least have to move."""
    left, found = {v: graph.get(v, set()) & nodes for v in nodes}, []
    while (cycle := shortest_cycle(left, nodes)):
        for a, b in zip(cycle, cycle[1:] + cycle[:1]):
            left[a] = left[a] - {b}
        found.append(cycle)
    return found


def breaking(graph, nodes):
    """The fewest edges without which these nodes have no cycle, by search over the shortest cycles."""
    def without(gone):
        return {v: {w for w in graph.get(v, ()) if w in nodes and (v, w) not in gone} for v in nodes}

    def disjoint(gone):
        return len(apart(without(gone), nodes))

    def search(gone, kept, room):
        cycle = shortest_cycle(without(gone), nodes)
        if cycle is None:
            return gone
        if room == 0 or disjoint(gone) > room:
            return None
        kept = set(kept)
        for edge in zip(cycle, cycle[1:] + cycle[:1]):
            if edge in kept:
                continue
            found = search(gone | {edge}, kept, room - 1)
            if found is not None:
                return found
            kept.add(edge)
        return None

    least = disjoint(set())
    for room in itertools.count(least):
        found = search(frozenset(), set(), room)
        if found is not None:
            return sorted(found)


def linked(symbols, source):
    """The edges between units, and of each unit and target the names and the state that it has."""
    arches, home, member, declared, _ = source
    link, private, public, hidden, state, open_ends, heap = ({} for _ in range(7))
    for arch in symbols:
        where = collections.defaultdict(list)
        for unit, rows in symbols[arch].items():
            seen = {r[0]: r for r in rows if r[1] != "LOCAL" and r[5]}
            # Rust exports names of its own between crates.
            public[unit, arch] = sorted(n for n, r in seen.items() if r[2] == "DEFAULT" and not re.match(r"_R|_ZN", n))
            hidden[unit, arch] = sorted(n for n, r in seen.items() if r[2] != "DEFAULT")
            state[unit, arch] = sorted((r[0] or "?", r[4], r[3]) for r in rows if r[6] and r[3] in ("OBJECT", "TLS"))
            for n, r in seen.items():
                where[n].append((unit, r[1]))
        for unit, rows in symbols[arch].items():
            own = set(public[unit, arch]) | set(hidden[unit, arch])
            for name, binding, *_ in (r for r in rows if r[5] is None and r[0]):
                there = [u for u, _ in where[name] if u != unit and (u != "ldso" or len(where[name]) == 1)]
                if name in own or LINKER.fullmatch(name):
                    continue
                if not there:
                    open_ends.setdefault((unit, name, binding), set()).add(arch)
                for other in there:
                    link.setdefault((unit, other), {}).setdefault(name, set()).add(arch)
            heap[unit, arch] = sorted({r[0] for r in rows if r[5] is None and r[0] in HEAP})
    crate_unit = {crate: unit for unit, crate in home.items()}
    for unit, paths in member.items():
        for path in paths:
            crate = path.split("/")[1]
            if crate != home[unit]:
                private.setdefault((unit, crate), set()).add(path.split("/src/")[1])
    edges = []
    for (unit, other), names in sorted(link.items()):
        for name, on in sorted(names.items()):
            how = "declared" if name in declared[unit] else "compiler" if name in IMPLIED else "assembly or macro"
            edges.append([unit, other, "call", name, "+".join(sorted(on)), how])
    for (unit, crate), found in sorted(private.items()):
        for f in sorted(found):
            edges.append([unit, crate_unit.get(crate, crate.removeprefix("velc-") + " (no unit)"), "include", f, "+".join(sorted(arches[unit])), "#[path]"])
    for (unit, name, binding), on in sorted(open_ends.items()):
        edges.append([unit, "-", "open", name, "+".join(sorted(on)), binding.lower()])
    return edges, link, private, public, hidden, state, heap


def tables(symbols, source):
    arches, home, member, _, assembly = source
    edges, link, private, public, hidden, state, heap = linked(symbols, source)
    lines = {p: (ROOT / p).read_text().count("\n") for paths in member.values() for p in paths}
    both = lambda table, unit: ";".join(f"{a}: {' '.join(v)}" for a in ARCHES if (v := table.get((unit, a)))) if \
        table.get((unit, ARCHES[0])) != table.get((unit, ARCHES[1])) else " ".join(table.get((unit, ARCHES[0])) or [])
    calls = collections.defaultdict(lambda: collections.defaultdict(list))
    for (unit, other), names in sorted(link.items()):
        for arch in ARCHES:
            n = [x for x, on in names.items() if arch in on]
            if n:
                calls[unit][arch].append(f"{other}({len(n)})")
    rows = []
    for unit in sorted(arches):
        own = [p for p in member[unit] if p.split("/")[1] == home[unit]]
        shown = {a: [f"{path_of(n)}[{size}]" for n, size, _ in state.get((unit, a), ())] for a in ARCHES}
        shown = {(unit, a): v for a, v in shown.items()}
        rows.append([
            unit, home[unit], "+".join(sorted(arches[unit])), len(own), sum(lines[p] for p in own), sum(lines[p] for p in member[unit]),
            *(len(public.get((unit, a), ())) for a in ARCHES), both(public, unit), both(hidden, unit),
            " ".join(f"{c.removeprefix('velc-')}({' '.join(sorted(f))})" for (u, c), f in sorted(private.items()) if u == unit),
            *(" ".join(calls[unit][a]) for a in ARCHES), both(heap, unit), both(shown, unit), assembly[unit]])
    write("units.tsv", ["unit", "crate", "targets", "own files", "own lines", "lines with included files", "public aarch64",
                        "public x86_64", "public names", "hidden names", "includes files of", "calls aarch64", "calls x86_64",
                        "malloc family", "shared state [bytes]", "global_asm"], rows)
    write("edges.tsv", ["from", "to", "kind", "name", "targets", "how"], edges)
    names_of = {}
    for a, b, kind, name, on, how in edges:
        if kind != "open":
            names_of.setdefault((a, b), []).append((kind, name, on, how))
    out = []
    for title, kinds in (("calls", {"call"}), ("calls and includes", {"call", "include"})):
        graph = collections.defaultdict(set)
        for (a, b), what in names_of.items():
            # Every unit needs the core for copies that the compiler makes; that is no choice of the source.
            if any(k in kinds and h != "compiler" for k, _, _, h in what):
                graph[a].add(b)
        for part in sorted(components(graph), key=lambda p: (-len(p), sorted(p))):
            cut = breaking(graph, part)
            inner = sum(len(graph[v] & part) for v in part)
            text = "; ".join(f"{a} -> {b}: " + " ".join(sorted({n for k, n, _, h in names_of[a, b] if k in kinds and h != "compiler"})) for a, b in cut)
            pairs = sorted((a, b) for a in part for b in graph[a] & part if a < b and a in graph[b])
            out.append([title, len(part), inner, " ".join(sorted(part)), " ".join(f"{a}<->{b}" for a, b in pairs),
                        "; ".join(" -> ".join([*c, c[0]]) for c in apart(graph, part)), len(cut), text])
    write("cycles.tsv", ["graph", "units", "edges inside", "members", "pairs that need each other", "cycles without a common edge",
                         "fewest edges", "one such set, with the names"], out)
    print(len(rows), "units", len(edges), "edges", len(out), "cyclic sets")


@functools.cache
def code(path):
    """The source without comments and without the names that it only hides."""
    text = (ROOT / path).read_text()
    text = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m[0]), text, flags=re.S)
    text = re.sub(r"(?m)(^|[\s;{},)])//.*$", r"\1", text)
    return re.sub(r"\.hidden[^\n\"]*", "", text)


@functools.cache
def owners(path):
    """[(where it starts, function)] of the functions with a body, and None where a foreign block starts."""
    text, found = code(path), []
    for m in re.finditer(r"(?m)^[ \t]*(?:pub(?:\([^)]*\))? )?(?:const |unsafe |safe |extern \"C\" |proof |spec |open |closed |uninterp )*fn (\w+)|extern \"C\"\s*\{", text):
        found.append((m.start(), m[1]))
    return sorted(found + [(start, name) for start, name, _ in by_macro(path)], key=lambda f: f[0])


@functools.cache
def by_macro(path):
    """[(where it starts, function, the other arguments)] of the functions that a macro of the file makes under its first argument."""
    text = code(path)
    makers = {m[1] for m in re.finditer(r"(?ms)^macro_rules! (\w+) \{\s*\(\s*\$(\w+)\s*:\s*ident\b(.*?)^\}", text)
              if re.search(rf"\bfn \${m[2]}\b", m[3])}
    return [(m.start(), m[2], m[3]) for name in makers for m in re.finditer(rf"(?ms)^({name})!\(\s*(\w+)\s*,(.*?)\);", text)]


@functools.cache
def words(path):
    """Where each word of the source is."""
    found = collections.defaultdict(list)
    for m in re.finditer(r"\w+", code(path)):
        found[m[0]].append(m.start())
    return found


@functools.cache
def imported_declaration(path, name):
    """Positions where a child imports a foreign function from the root."""
    parent = str(pathlib.PurePath(path).with_name("lib.rs"))
    if not (ROOT / parent).is_file():
        parent = str(pathlib.PurePath(path).with_name("standalone.rs"))
    if path == parent or not path.endswith(".rs") or not (ROOT / parent).is_file():
        return set()
    module = re.escape(pathlib.PurePath(path).stem)
    if not re.search(rf"(?m)^mod {module};$", code(parent)) or not declares(parent, name):
        return set()
    found = {m.start() for m in re.finditer(r"(?m)^use super::\*;", code(path))}
    for m in re.finditer(r"(?m)^use super::\{([^;]*)\};", code(path)):
        # Do not take a name in a nested group such as binary80::{...}.
        group = re.sub(r"\{[^{}]*\}", lambda part: " " * len(part[0]), m[1])
        if "{" not in group:
            for item in re.finditer(rf"(?:^|,)\s*({re.escape(name)})\s*(?=,|$)", group):
                found.add(m.start(1) + item.start(1))
    return found


@functools.cache
def forwarded(path):
    """Local names that an owned! wrapper forwards to an extern C function."""
    text = code(path)
    arm = re.search(r"(?ms)^macro_rules! owned \{(.*?)^\}", text)
    if not arm or not re.search(r"fn \$name\(", arm[1]):
        return {}
    aliases = {}
    for use in re.finditer(r"(?ms)^owned! \{([^}]*)\}", text):
        if re.search(r"(?:c::)?\$c\(", arm[1]):
            aliases.update(re.findall(r"(\w+)\s*=\s*(\w+);", use[1]))
        elif "c::$name(" in arm[1]:
            aliases.update((n, n) for n in re.findall(r"\w+", use[1]))
    return aliases


@functools.cache
def double_wrappers(path):
    """The left side of through_double! is a Rust function, the right a C declaration."""
    text = code(path)
    arm = re.search(r"(?ms)^macro_rules! through_double \{(.*?)^\}", text)
    if not arm or not all(token in arm[1] for token in ('unsafe extern "C"', 'fn $double(', 'fn $name(')):
        return []
    if not re.search(r"(?:c::|= )\$double\(", arm[1]):
        return []
    return [(m.start(), m.end(), re.findall(r"(\w+)\s*=\s*(\w+);", m[1]))
            for m in re.finditer(r"(?ms)^through_double! \{([^}]*)\}", text)]


@functools.cache
def rust_body(path, name):
    return (any(local == name for _, _, pairs in double_wrappers(path) for local, _ in pairs)
            or bool(re.search(rf"(?m)^pub fn {re.escape(name)}\([^;{{]*\{{", code(path))))


@functools.cache
def sayers(path, name, called):
    """The functions in this file that say the name, or only those that call it; None is outside of all."""
    text, found = code(path), set()
    if path.endswith(".S"):
        # Count every reference, including ones outside a sized function.
        ranges = [(m.start(), m.end(), m[1]) for m in re.finditer(
            r"(?ms)^begin (\w+),[^\n]*$.*?^done \1$", text)]
        for m in re.finditer(r"(?m)^([.\w]+):[ \t]*$", text):
            end = re.search(rf"(?m)^[ \t]*\.size\s+{re.escape(m[1])},", text[m.end():])
            if end:
                ranges.append((m.start(), m.end() + end.end(), m[1]))
        if ranges:
            return {next((f for a, b, f in ranges if a <= at < b), None) for at in words(path).get(name, ())}
    # Declarations are not calls. Resolve the local name of a forwarding wrapper
    # before attributing its uses, including sqrt = sqrtf in binary32.
    aliases = forwarded(path) if path.endswith(".rs") else {}
    declarations = [(m.start(), m.end()) for m in re.finditer(r"(?m)^(?:linked|plain)!\s*\{[^{}]*\}", text)]
    # AArch64 imports the packed adapters in place of the x86 declarations.
    if declares(path, name):
        declarations += [(m.start(), m.end()) for m in re.finditer(r"(?m)^use (?:super::)?packed::\{[^{}]*\};", text)]
    if aliases:
        declarations += [(m.start(), m.end()) for m in re.finditer(r"(?m)^owned! \{[^{}]*\}", text)]
    wrappers = double_wrappers(path) if path.endswith(".rs") else []
    for start, end, pairs in wrappers:
        declarations.append((start, end))
        found.update(local for local, foreign in pairs if foreign == name)
    names = {n for n, target in aliases.items() if target == name}
    if name not in aliases or aliases[name] == name:
        names.add(name)
    for at, word in ((pos, n) for n in names for pos in words(path).get(n, ())):
        if any(a <= at < b for a, b in declarations):
            continue
        line, end = text[text.rfind("\n", 0, at) + 1:at], at + len(word)
        # A qualified reference to a sibling's Rust body is not a second
        # foreign edge. c::pow inside the forwarding module still counts.
        if path.endswith(".rs") and (prefix := re.search(r"\b(\w+)::$", line)):
            sibling = str(pathlib.PurePath(path).with_name(prefix[1] + ".rs"))
            if (ROOT / sibling).is_file() and double_wrappers(sibling) and rust_body(sibling, word):
                continue
        if wrappers and not line.endswith("::") and rust_body(path, word) and text[end:end + 1] == "(":
            continue
        if line.endswith("$") and re.search(rf"\${re.escape(word)}:ident\b", text):
            continue  # The invocation supplies the name, not the parameter.
        if re.search(r"\bfn $|\bstatic (mut )?$", line) or at in imported_declaration(path, name):
            continue
        if line.endswith('link_name = "'):
            # The source calls it by the name of the declaration below, which other files see if it is public.
            other = re.compile(r'"\)?\]\s*(?:#\[.*\]\s*)*(pub\S* )?(?:safe |unsafe )?(?:fn|static(?: mut)?) (\w+)').match(text, end)
            found |= other and other[2] != name and sayers(path, other[2], called) or {None}
            if other and other[1]:
                found.add(None)
            continue
        if line.endswith(".") or called and (line.endswith("::") or text[end:end + 1] != "("):
            continue
        found.add(next((n for start, n in reversed(owners(path)) if start <= at), None))
    return found


def sizes(crates, files, starts, text, place, row_of, defined, member, above, symbols):
    """What each crate would have if the parts moved as they are."""
    import ledger
    trusted = {"external-body", "assume-specification", "external-spec", "ghost-assume-new", "tracked-assume-new", "unchecked-attribute"}
    count = collections.defaultdict(collections.Counter)
    for (kind, what), crate in place.items():
        if kind == "unit":
            count[crate]["units"] += 1
    for path in files:
        lines = text[path].count("\n")
        for (at, name), (end, _) in zip(starts[path], [*starts[path][1:], (len(text[path]), None)]):
            if other := place.get(("name", f"{path}:{name}")):
                n = text[path].count("\n", at, end)
                count[other]["lines"] += n
                lines -= n
        count[place[row_of(path)]]["lines"] += lines
    with (ROOT / "docs/porting/trust-ledger.tsv").open() as rows:
        for row in csv.DictReader(rows, delimiter="\t", quoting=csv.QUOTE_NONE):
            path = row["location"].rpartition(":")[0]
            if row["context"] == "shipped":
                crate = place[row_of(path, row["function"].split("::")[-1])]
                count[crate]["trusted"] += row["kind"] in trusted
                count[crate]["unsafe"] += row["kind"].startswith("unsafe-")
                count[crate]["assembly"] += row["kind"] in ("asm", "global-asm", "naked-asm")
    state, public = collections.defaultdict(dict), collections.defaultdict(set)
    for arch in ARCHES:
        for unit, there in symbols[arch].items():
            if ("unit", unit) not in place:
                continue
            for name, binding, visibility, sort, size, section, writable in there:
                if section and writable and sort in ("OBJECT", "TLS"):
                    parts = path_of(name or "?").split("::")
                    where = {place[row_of(p, parts[-1])] for p in member[unit] if re.search(rf"\bstatic (?:mut )?{re.escape(parts[-1])}\b", text[p])}
                    crate = where.pop() if len(where) == 1 else place[defined(unit, parts[-1])]
                    state[crate][unit, parts[-1]] = size
                elif section and binding != "LOCAL" and visibility == "DEFAULT" and sort == "FUNC" and not re.match(r"_R|_ZN", name):
                    public[place[defined(unit, name)]].add(name)
    rows = []
    for c in (c["crate"] for c in crates):
        n = count[c]
        most = sorted(state[c].items(), key=lambda x: (-x[1], x[0]))
        again = sum(count[d]["lines"] for d in above[c] | {c})
        rows.append([c, n["units"], n["lines"], again, len(public[c]), n["trusted"], n["unsafe"], n["assembly"], len(most), sum(z for _, z in most),
                     " ".join(f"{u}:{s}[{z}]" for (u, s), z in most)])
    write("sizes.tsv", ["crate", "units", "lines", "lines to prove after a change", "public functions", "trusted items", "unsafe", "assembly", "static objects", "bytes", "objects"], rows)


def table(name):
    return list(csv.DictReader((OUT / name).open(), delimiter="\t", quoting=csv.QUOTE_NONE))


def still(crates, source):
    """{folder that a crate has already: the units that still include it, and compile it again}"""
    _, _, member, *_ = source
    return {f: sorted(u for u, paths in member.items() if any(p.startswith(f"crates/{f}/") for p in paths))
            for c in crates for f in c["shared"].split()}


def declares(path, name):
    """The file has the declaration of a C function with this name."""
    text = code(path)
    return any(re.search(rf"\b{re.escape(name)}\b", text[m.end():text.find("\n}", m.end())])
               for m in re.finditer(r"extern \"C\"\s*\{|linked!\s*\{", text))


def calls_by_name(path, function, name):
    """The function in this file calls the C function by its public name, and not a Rust function that is called the same."""
    if path.endswith(".S"):
        body = re.search(rf"(?ms)^(?:entry {re.escape(function)}|begin {re.escape(function)},[^\n]*)$(.*?)^done {re.escape(function)}$", code(path))
        if not body:
            label = re.escape(function)
            body = re.search(rf"(?ms)^{label}:[ \t]*$(.*?)^[ \t]*\.size[ \t]+{label},", code(path))
        return bool(body and re.search(rf"\b(?:jmp|call|bl?)\s+{re.escape(name)}\b", body[1]))
    text = code(path)
    if any((function, name) in pairs for _, _, pairs in double_wrappers(path)):
        return True
    # A packed adapter calls a same-named C function in its imported module.
    if function == name and re.search(rf'(?ms)^\s*mod imported \{{[^{{}}]*unsafe extern "C" \{{[^{{}}]*\bfn {re.escape(name)}\(', text):
        if any(next((n for start, n in reversed(owners(path)) if start <= m.start()), None) == function
               for m in re.finditer(rf"\bimported::{re.escape(name)}\(", text)):
            return True
    if double_wrappers(path) and "mod c {" in text:
        if declares(path, name) and any(
                next((n for start, n in reversed(owners(path)) if start <= m.start()), None) == function
                for m in re.finditer(rf"\bc::{re.escape(name)}\(", text)):
            return True
    given = any(made == function and re.search(rf"\b{re.escape(name)}\b", rest) for _, made, rest in by_macro(path))
    # An entry may call another entry defined in the same file by its C name.
    entry = path.startswith("crates/velc-c/src/") and re.search(
        rf'#\[unsafe\(no_mangle\)\]\s*pub (?:unsafe )?extern "C" fn {re.escape(name)}\(', code(path))
    if path.startswith("crates/velc-c/src/"):
        for at in words(path).get(name, ()):
            prefix = re.search(r"\bcrate::(\w+)::$", code(path)[:at])
            if not prefix or not code(path).startswith("(", at + len(name)):
                continue
            sibling = f"crates/velc-c/src/{prefix[1]}.rs"
            owner = next((n for start, n in reversed(owners(path)) if start <= at), None)
            if owner == function and (ROOT / sibling).is_file() and re.search(
                    rf'#\[unsafe\(no_mangle\)\]\s*pub (?:unsafe )?extern "C" fn {re.escape(name)}\(', code(sibling)):
                return True
    return bool(declares(path, name) or imported_declaration(path, name) or entry) and (given or function in sayers(path, name, True))


def named_calls(rows, home):
    """What is wrong in public-calls.tsv. A call is there because musl makes it, or until its unit moves."""
    with (ROOT / "docs/porting/musl-map.tsv").open() as lines:
        musl = {r[0]: r[1].split() for r in csv.reader(lines, delimiter="\t", quoting=csv.QUOTE_NONE)}
    wrong = []
    for row in rows:
        place, function, name, source, unit = row.values()
        what = f"{place}: {function} calls {name}"
        if bool(source) == bool(unit):
            wrong.append(f"either musl makes the call or it is there until a unit moves: {what}")
        # musl-map.tsv has the file of AArch64 where there is one, and the other processor can use the common one.
        elif source and not {function} & {*musl.get(source, ()), *musl.get("/aarch64/".join(source.rsplit("/", 1)), ())}:
            wrong.append(f"{source} of musl has no such function: {what}")
        elif unit and home.get(unit) != place.split("/")[1]:
            wrong.append(f"{unit} is not the unit of the file: {what}")
        if not (ROOT / place).is_file() or not calls_by_name(place, function, name):
            wrong.append(f"no such call any more, remove the row: {what}")
    return wrong


def assignment(symbols, source, links, crates, rows, measure=False, named=()):
    """Every unit, shared crate and moved part has one crate, and nothing needs a crate that its own may not use.
    The answer is what is wrong, and the uses that nothing needs now."""
    wrong = []
    order = {c["crate"]: i for i, c in enumerate(crates)}
    uses = {c["crate"]: set(c["uses"].split()) for c in crates}
    layer = {c["crate"]: int(c["layer"]) for c in crates}
    # The parts of a crate that is not divided, each of which may only use the ones before it.
    modules = {c["crate"]: {m: i for i, m in enumerate(c["modules"].split())} for c in crates}
    for c in crates:
        for used in uses[c["crate"]]:
            if order[used] >= order[c["crate"]] or layer[used] > layer[c["crate"]]:
                wrong.append(f"{c['crate']} uses {used}, which is not below it")
    wrong += [f"no unit includes {f} any more: move its files into the crate" for f, u in still(crates, source).items() if not u]
    place, step, module = {}, {}, {}
    for row in rows:
        if None in row or None in row.values():
            raise SystemExit(f"assignment.tsv: not six columns: {row['what']}")
        kind, _, what = row["what"].partition(" ")
        if (kind, what) in place:
            wrong.append(f"twice: {row['what']}")
        if row["crate"] not in layer or int(row["layer"]) != layer[row["crate"]]:
            wrong.append(f"no such crate and layer: {row['what']}")
        place[kind, what] = row["crate"]
        step[kind, what] = int(row["step"] or 0)
        module[kind, what] = row["module"]
        if kind != "hook" and bool(row["module"]) != bool(modules.get(row["crate"])) or row["module"] and row["module"] not in modules[row["crate"]]:
            wrong.append(f"no such module of {row['crate']}: {row['what']} {row['module']}")
        # It must not become the place for whatever is left.
        if row["crate"] == "velc-misc" and not row["reason"]:
            wrong.append(f"velc-misc needs a reason: {row['what']}")

    _, home, member, _, _ = source
    wrong += named_calls(named, home)
    public = {(r["place"], r["function"], r["calls"]) for r in named}
    unit_of = {crate.removeprefix("velc-"): unit for unit, crate in home.items()}
    # The compiler checks what is in a crate already. If units still include its folder, their side of it is checked here.
    ready = {c["crate"] for c in crates if c["built"]}
    built = ready - {f for c in crates for f in c["shared"].split()}
    for c in ready:
        place["unit", c], step["unit", c], module["unit", c] = c, 0, ""
    files = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "crates").rglob("*") if p.suffix in (".rs", ".S"))
    files = [f for f in files if f.split("/")[1] not in built]
    folders = {f.split("/")[1].removeprefix("velc-") for f in files}
    expected = {("unit", u) for u in home} | {("shared", f) for f in folders if f not in unit_of}
    listed = {k for k in place if k[0] in ("unit", "shared") and k[1] not in ready}
    wrong += [f"not assigned: {' '.join(k)}" for k in sorted(expected - listed)]
    wrong += [f"does not exist: {' '.join(k)}" for k in sorted(listed - expected)]
    wrong += [f"does not exist: file {w}" for k, w in place if k == "file" and w not in files]

    def of_file(path):
        folder = path.split("/")[1].removeprefix("velc-")
        whole = ("unit", unit_of[folder]) if folder in unit_of else ("shared", folder)
        return next((k for k in (("file", path), whole) if k in place), None)

    def row_of(path, *names):
        """The row that says where this function or static goes: one of its names, its file, or the unit."""
        return next((k for k in (("name", f"{path}:{n}") for n in names) if k in place), None) or of_file(path)

    # The crate and each unit would have one of its own, and a lock or a list that is there twice is none.
    wrong += [f"{p} is compiled by units and by a crate, and defines the static {n}" for c in crates for f in c["shared"].split()
              for p in files if p.startswith(f"crates/{f}/") and p.endswith(".rs") for n in statics(p)]
    text = {f: code(f) for f in files}
    starts = {f: owners(f) for f in files}
    for (kind, what) in place:
        if kind == "name":
            path, _, name = what.rpartition(":")
            if path not in files or not re.search(rf"\b(?:fn|static mut|static) {name}\b", text[path]):
                wrong.append(f"does not exist: name {what}")

    def homes(path, name, called=False):
        """The rows of the functions in this file that say the name, or only of those that call it."""
        return {row_of(path, inside) for inside in sayers(path, name, called)}

    # The names that a file defines, and what each is another name of.
    made = {f: {n: None for n in re.findall(r"\b(?:fn|static mut|static) (\w+)|\.globa?l (\w+)|^ +(\w+) = (?:raw|point) ", text[f], re.M) for n in n if n}
            | dict(re.findall(r"\.set (\w+)\s*,\s*(\w+)", text[f])) for f in files}

    @functools.cache
    def defined(unit, name):
        """Where the unit has the name."""
        folders = {p.split("/")[1] for p in member[unit]}
        mine = sorted(member[unit]) + [f for f in files if f.endswith(".S") and f.split("/")[1] in folders]
        for path in mine:
            if name in made[path]:
                target = made[path][name]
                return row_of(path, name, target)
        # A macro makes it: the shared file that has the word, if there is one.
        return next((of_file(p) for p in mine if p.split("/")[1] != home[unit] and re.search(rf"\b{re.escape(name)}", text[p])), ("unit", unit))

    several = collections.defaultdict(set)
    defaults, strong = set(), set()
    for arch in symbols:
        for unit, there in symbols[arch].items():
            for r in there:
                if r[1] != "LOCAL" and r[5]:
                    several[r[0], arch].add(unit)
                    (defaults if r[1] == "WEAK" else strong).add((r[0], arch))
    hooks = {w for k, w in place if k == "hook"}
    if "x86_64" not in symbols:
        hooks.difference_update(X86_HOOKS)
    double = {n for (n, _), u in several.items() if len({place[defined(x, n)] for x in u if ("unit", x) in place}) > 1} if not wrong else hooks
    # Two units assigned to the same future crate can already share an archive hook.
    double.update(n for n, arch in defaults & strong if len(several[n, arch]) > 1)
    wrong += [f"two crates define it: {n}" for n in sorted(double - hooks)] + [f"is no hook: {n}" for n in sorted(hooks - double)]
    # A private entry used by unmoved units has the dependency of the Rust
    # function it forwards to. Check both the forwarding body and ELF visibility.
    bridges = {
        "__velc_attr_init": ("attributes", " -> i32", "unsafe { a.write(live_defaults(headers)) };\n    0"),
        "__pthread_key_atfork": ("keys", "", "keys::atfork(who)"),
    }
    bridges.update({
        "__velc_mo_translation": ("mo", r" -> \*const u8", "unsafe { velc_text::mo::translation(data, size, key, key_size, out) }"),
        "__mo_lookup": ("mo", r" -> \*const c_char", "unsafe { velc_text::mo::lookup(data, size, key) }"),
        "__velc_gamma_sin": ("math", " -> f64", "velc_math::trig::gamma_sin(x)"),
        "__velc_gamma_cos": ("math", " -> f64", "velc_math::trig::gamma_cos(x)"),
        "__velc_lgamma_sindf": ("math", " -> f32", "velc_math::trig32::lgamma_sindf(x)"),
        "__velc_lgamma_cosdf": ("math", " -> f32", "velc_math::trig32::lgamma_cosdf(x)"),
    })
    for name, (part, result, call) in bridges.items():
        header = {"mo": "libintl", "math": "math"}.get(part, "pthread")
        body = rf'fn {name}\([^)]*\){result}\s*\{{\s*{re.escape(call)}\s*\}}'
        if not re.search(body, code(f"crates/velc-c/src/{header}.rs")):
            wrong.append(f"not a forwarding entry: {name}")
        # The loader hides __mo_lookup at the final link, not in the archive.
        visibility = "DEFAULT" if name == "__mo_lookup" else "HIDDEN"
        for arch, objects in symbols.items():
            if not any(r[0] == name and r[1] == "GLOBAL" and r[2] == visibility and r[5] for r in objects.get("velc-c", [])):
                wrong.append(f"no {visibility.lower()} definition of {name} in velc-c on {arch}")
        place["bridge", name], step["bridge", name], module["bridge", name] = {
            "mo": ("velc-text", 16, ""), "math": ("velc-math", 13, ""),
        }.get(part, ("velc-thread", 5, part))
    # These entries forward to base, never back through its caller-side
    # declarations. Environment readers still call the public getenv.
    base_entries = {
        "__errno_location": ("errno", "errno_pointer()"),
        "__h_errno_location": ("netdb", "velc_base::raw::h_errno_location()"),
        "__velc_read_plain": ("unistd", "unsafe { plain::read_plain(fd, buf, len) }"),
        "__velc_write_plain": ("unistd", "unsafe { plain::write_plain(fd, buf, len) }"),
        "__velc_close_plain": ("unistd", "plain::close(fd)"),
        "__velc_open_plain": ("fcntl", "unsafe { open_path(path, flags, mode) }"),
        "__getauxval": ("auxv", "velc_base::auxv::getauxval(key)"),
        "getenv": ("stdlib", "unsafe { environment::getenv(name) }"),
        "secure_getenv": ("stdlib", "unsafe { environment::secure_getenv(name) }"),
    }
    for name, (header, call) in base_entries.items():
        body = rf'fn {name}\([^)]*\)[^{{]*\{{\s*{re.escape(call)}\s*\}}'
        if not re.search(body, code(f"crates/velc-c/src/{header}.rs")):
            wrong.append(f"not a forwarding entry: {name}")
        if name.endswith("_plain"):
            for arch, objects in symbols.items():
                if not any(r[0] == name and r[1] == "GLOBAL" and r[2] == "HIDDEN" and r[5] for r in objects.get("velc-c", [])):
                    wrong.append(f"no hidden definition of {name} in velc-c on {arch}")
        place["bridge", name], step["bridge", name], module["bridge", name] = "velc-base", 1, ""
    if ".set getauxval, __getauxval" not in code("crates/velc-c/src/auxv.rs"):
        wrong.append("getauxval is not an alias of __getauxval")
    needs = collections.defaultdict(set)
    for unit, other, kind, name, _, how in links:
        if kind == "call" and how != "compiler" and name not in hooks:
            if name in HEAP and not name.startswith("__velc_"):
                continue
            bridge = ("bridge", "__getauxval" if name == "getauxval" else name)
            to = bridge if other == "velc-c" and bridge in place else defined(other, name)
            said = [p for p in member[unit] if name in words(p)]
            calls = {(p, who, name) for p in said for who in sayers(p, name, False)} if other == "velc-c" else set()
            if calls and calls <= public:
                continue  # A program with a function of this name gets it here too, so an entry is called.
            seen = set().union(*(homes(p, name) for p in said if p.split("/")[1] == home[unit] or declares(p, name)))
            if not seen and any(re.search(rf"\b{re.escape(name)}\b", (ROOT / p).read_text()) for p in files if p.split("/")[1] == home.get(unit)):
                continue  # Only hidden there.
            for mine in seen or {("unit", unit)}:
                needs[mine, to].add(f"{unit} -> {other}: {name}")
    for path in files:
        for target in re.findall(r'#\[path = "(?:\.\./)+(velc-[^"]+\.rs)"\]', text[path]):
            if (there := "crates/" + target) in files:
                needs[of_file(path), of_file(there)].add(f"{path} includes {target}")
    # Inside a folder that is divided, from each function to the functions and statics of the others.
    divided = {w.split(":")[0].split("/")[1] for k, w in place if k in ("file", "name")}
    for folder in sorted(divided):
        inside, at = [f for f in files if f.split("/")[1] == folder and f.endswith(".rs")], collections.defaultdict(set)
        for f in inside:
            # What is private in a file without modules of its own is seen by that file only.
            inner = bool(re.search(r"\bmod \w+;", text[f]))
            for before, sort, name in re.findall(r"(?m)^((?:[\w()\"]+ )*)(fn|static mut|static) (\w+)", text[f]):
                at[name, sort].add((None if inner or before.startswith("pub") else f, row_of(f, name)))
        for f in inside:
            if not re.search(r"\b(?:super|crate)::|\bmod \w+;", text[f]):
                continue  # It names nothing outside itself.
            for (name, sort), there in at.items():
                there = {row for only, row in there if only in (None, f)}
                if len(there) == 1 and name not in hooks:
                    for mine in homes(f, name, sort == "fn"):
                        needs[mine, next(iter(there))].add(f"{f}: {name}")
    needs = {k: v for k, v in needs.items() if None not in k and all(x in place for x in k)}  # Not assigned, which is said above.
    up = collections.defaultdict(set)
    for (a, b), why in sorted(needs.items()):
        if place[a] != place[b] and place[b] not in uses[place[a]]:
            up[f"{place[a]} may not use {place[b]}"] |= why
        elif place[a] == place[b] and (order_in := modules[place[a]]) and order_in.get(module[a], 0) < order_in.get(module[b], 0):
            up[f"in {place[a]}, {module[a]} may not use {module[b]}"] |= why
        elif step[a] < step[b] and a[1] not in ready:
            up[f"step {step[a]} needs something of step {step[b]}"] |= why
    wrong += [f"{k}: " + "; ".join(sorted(v)) for k, v in sorted(up.items())]
    needs = {(place[a], place[b]) for a, b in needs}
    if not wrong:
        # What has to be proved again after a change.
        above, last = {c: {d for d in uses if c in uses[d]} for c in uses}, None
        while above != last:
            last, above = above, {c: v.union(*(above[d] for d in v)) for c, v in above.items()}
    if measure and not wrong:
        sizes(crates, files, starts, text, place, row_of, defined, member, above, symbols)
    spare = [f"{a} -> {b}" for a in uses for b in sorted(uses[a]) if (a, b) not in needs]
    return wrong, spare


def check(symbols, source, measure=False):
    crates = table("crates.tsv")
    wrong, spare = assignment(symbols, source, linked(symbols, source)[0], crates, table("assignment.tsv"), measure, table("public-calls.tsv"))
    print("\n".join(wrong) or "every part has one crate, and every edge goes down")
    print("uses without an edge now:", "; ".join(spare) or "none")
    for folder, left in still(crates, source).items():
        print(f"{len(left)} units still include {folder} and do not import it:", *left)
    return bool(wrong)


def planted(symbols, source):
    """The check refuses tables with one error each, and says which it is."""
    def change(key, **values):
        return lambda crates, rows, _: next(r for r in [*crates, *rows] if key == r.get("what", r["crate"])).update(values)

    def without(what):
        return lambda crates, rows, _: rows.remove(next(r for r in rows if r["what"] == what))

    def call(function, name, /, **values):
        """The row of public-calls.tsv for this call says something else, or without `values` it is not there."""
        def plant(crates, rows, named):
            row = next(r for r in named if (r["function"], r["calls"]) == (function, name))
            row.update(values) if values else named.remove(row)
        return plant
    until = "not musl, until this unit moves"

    cases = (
        ("no such call any more, remove the row: crates/velc-quad/src/exponential.rs: exp calls log", call("exp", "exp", calls="log")),
        ("not assigned: unit sem", without("unit sem")),
        ("does not exist: unit nothing", change("unit sem", what="unit nothing")),
        ("twice: unit sem", lambda crates, rows, _: rows.append(next(r for r in rows if r["what"] == "unit sem"))),
        ("no such crate and layer: unit sem", change("unit sem", layer="1")),
        ("velc-os uses velc-stdio, which is not below it", change("velc-os", uses="velc-base velc-lock velc-bytes velc-alloc velc-thread velc-stdio")),
        ("no unit includes velc-nothing any more", change("velc-base", shared="velc-nothing")),
        ("crates/velc-rt/src/lib.rs is compiled by units and by a crate, and defines the static __velc_cancel_lease_fork_child", change("velc-base", shared="velc-rt")),
        ("velc-stdio may not use velc-text", change("velc-stdio", uses="velc-base velc-lock velc-bytes velc-thread velc-os")),
        ("velc-base may not use velc-os", change("unit dirfd", crate="velc-base", layer="1")),
        # It calls fdopen by another name.
        ("velc-os may not use velc-stdio", change("name crates/velc-tmpfile/src/standalone.rs:tmpfile", crate="velc-os", layer="2")),
        ("step 3 needs something of step 9", change("shared bytes", step="9")),
        # A condition still calls mutex_unlock directly; thread exit uses a hook now.
        ("in velc-thread, condition may not use rwlock", change("unit wait", module="rwlock")),
        ("two crates define it: __velc_robust_cleanup", without("hook __velc_robust_cleanup")),
        ("two crates define it: __velc_tsd_destructors", without("hook __velc_tsd_destructors")),
        ("no such module of velc-thread: unit wait", change("unit wait", module="")),
        ("velc-misc needs a reason: unit regex", change("unit regex", reason="")),
        ("velc-bytes may not use velc-c: dup -> velc-c: wmemcpy", call("wcsdup", "wmemcpy")),
        ("velc-math may not use velc-c: cexp -> velc-c: sin", call("cexp", "sin")),
        # A function `new` of another unit is not the one of glob.
        ("velc-misc may not use velc-c: glob -> velc-c: strndup", call("new", "strndup", place="crates/velc-regex/src/room.rs")),
        ("no such call any more, remove the row: crates/velc-glob/src/system.rs: open calls strndup", call("new", "strndup", function="open")),
        ("no such call any more, remove the row: crates/velc-c/src/binary80.S: scalbnl calls scalbnl", call("ldexpl", "scalbnl", function="scalbnl")),
        ("no such call any more, remove the row: crates/velc-c/src/fma80.S: fmal calls scalbn",
         call("fma", "scalbn", place="crates/velc-c/src/fma80.S", function="fmal")),
        ("no such call any more, remove the row: crates/velc-bessel0/src/binary32_aarch64.rs: common0 calls sqrt", call("common0", "sqrtf", calls="sqrt")),
        ("no such call any more, remove the row: crates/velc-bessel0/src/bessel1f.S: .Lvelc_bessel1f_common calls sqrt", call(".Lvelc_bessel1f_common", "sqrtf", calls="sqrt")),
        ("no such call any more, remove the row: crates/velc-c/src/math.rs: scalbf calls scalbn", call("scalb", "scalbn", function="scalbf")),
        ("either musl makes the call or it is there until a unit moves: crates/velc-dup/src/standalone.rs: wcsdup calls wcslen", call("wcsdup", "wcslen", **{until: "dup"})),
        ("src/string/wcslen of musl has no such function: crates/velc-dup/src/standalone.rs: wcsdup calls wcslen", call("wcsdup", "wcslen", **{"musl source": "src/string/wcslen"})),
        ("dup is not the unit of the file: crates/velc-glob/src/system.rs: new calls strndup", call("new", "strndup", **{until: "dup"})),
        ("two crates define it: dlopen", without("hook dlopen")),
        ("is no hook: strlen", lambda crates, rows, _: rows.append({**next(r for r in rows if r["what"] == "hook dlopen"), "what": "hook strlen"})),
    )
    if "x86_64" in symbols:
        cases += tuple((f"two crates define it: {name}", without(f"hook {name}")) for name in X86_HOOKS)
    failed, links = 0, linked(symbols, source)[0]
    for says, plant in cases:
        crates, rows, named = table("crates.tsv"), table("assignment.tsv"), table("public-calls.tsv")
        plant(crates, rows, named)
        wrong, _ = assignment(symbols, source, links, crates, rows, named=named)
        if not any(w.startswith(says) for w in wrong):
            failed += 1
            print(f"planted, but not refused: {says}; got {wrong}"[:1000])
    print(f"{len(cases) - failed} of {len(cases)} wrong tables refused")
    return bool(failed)


if __name__ == "__main__":
    command, where = (sys.argv[1:] + [None, None])[:2]
    if len(sys.argv) == 3 and command == "objects":
        pack(pathlib.Path(where))
    elif len(sys.argv) == 3 and command == "unpack":
        unpack(pathlib.Path(where))
    elif len(sys.argv) in (2, 3) and command == "check":
        found, there = sources(), objects(pathlib.Path(where)) if where else saved()
        sys.exit(check(there, found) or planted(there, found))
    elif len(sys.argv) == 1:
        found = sources()
        tables(saved(), found)
        sys.exit(check(saved(), found, measure=True))
    else:
        raise SystemExit(__doc__)
