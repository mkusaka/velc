#!/usr/bin/env python3
"""Check that calls between units rest on the entries of velc-base.

usage: contracts.py            write docs/porting/contracts.tsv
       contracts.py --check    fail if it is out of date
       contracts.py --wrong    show that the check finds what it is for
       contracts.py --archive libc.a [--nm NM]    compare with the linked objects

What the compilers check is not repeated here: `defined!` makes rustc compare the
type, the ABI and the safety with the definition on each target, and makes Verus
prove the contract. This script finds what they cannot see, because each unit is
compiled alone: a declaration that is not from the entry, an entry without
`defined!` or with it in another unit, a function that is called safe although
something which it reaches is not, and a symbol that another object defines.
"""
import argparse
import collections
import pathlib
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools/ledger"))
PLACE = "crates/velc-base/src/contracts.rs"
TABLE = "docs/porting/contracts.tsv"
PENDING = "docs/porting/contracts-pending.tsv"
HIDDEN = ("add sub mul div rem neg not bitand bitor bitxor shl shr eq ne partial_cmp cmp lt le gt ge index index_mut "
          "deref deref_mut drop from into next add_assign sub_assign mul_assign").split()
COLUMNS = ("function", "kind", "defined in", "linked in", "rests on")


def plain_text(text):
    return re.sub(r"//[^\n]*", "", text)


def entries(text):
    """Name and kind of every entry. Each one has to be the macro of its name."""
    text, found = plain_text(text), {}
    for block in re.findall(r"^plain! \{\n(.*?)^\}", text, re.S | re.M):
        for name in re.findall(r"^\s*(\w+)\(", block, re.M):
            found[name] = "plain" if name not in found else "twice"
    for macro, kind, name in re.findall(r"macro_rules! (\w+) \{\s*\(\$side:ident\) => \{\s*\$crate::\$side! \{\s*(safe |plain )?fn (\w+)\(", text):
        if macro != name or name in found:
            raise SystemExit(f"{PLACE}: the entry {macro} is for {name}")
        found[name] = kind.strip() or "unsafe"
    if not found or "twice" in found.values():
        raise SystemExit(f"{PLACE}: the entries were not understood")
    return found


def named(text, macro):
    return [name for group in re.findall(rf"^{macro}! \{{([^}}]*)\}}", plain_text(text), re.M) for name in group.split()]


def registers_only(source, row):
    """An `asm!` that touches no memory, by its own options."""
    lines = source.splitlines()[row["line"] - 1:]
    text = "\n".join(lines)
    depth = 0
    for at in range(row["column"] - 1, len(text)):
        depth += (text[at] in "{(") - (text[at] in "})")
        if depth == 0 and text[at] in "})":
            break
    body = text[row["column"] - 1:at + 1]
    calls = re.findall(r"\basm!\s*[({](.*?)options\(([^)]*)\)", body, re.S)
    return bool(calls) and len(calls) == len(re.findall(r"\basm!", body)) and all("nomem" in options for _, options in calls)


class Source:
    def __init__(self, ledger, changed=None):
        self.ledger = ledger
        files = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "crates").rglob("*.rs"))
        self.text = {path: (ROOT / path).read_text() for path in files}
        self.facts = ledger.scan(ROOT, files)
        if changed:
            with tempfile.TemporaryDirectory() as scratch:
                for path, text in changed.items():
                    (pathlib.Path(scratch) / path).parent.mkdir(parents=True, exist_ok=True)
                    (pathlib.Path(scratch) / path).write_text(text)
                self.facts.update(ledger.scan(pathlib.Path(scratch), sorted(changed)))
            self.text.update(changed)
        self.units = ledger.units()
        self.ways, mounted = ledger.reach(self.facts, self.units, ROOT, imported=True)
        self.names = ledger.Names(self.facts, self.ways, mounted)

    def shipped(self, path, cfg=()):
        """Units and targets in which this is compiled."""
        found = collections.defaultdict(set)
        for unit, arches, way in self.ways.get(path, ()):
            context, on = self.ledger.contexts((*way, *cfg))
            if context == "shipped":
                found[unit] |= set(on) & set(arches)
        return found

    def index(self, near):
        """The functions of these files by name, and those of each file that no name shows."""
        by_name, made = collections.defaultdict(list), collections.defaultdict(list)
        for p in near:
            for i, f in enumerate(self.facts[p]["functions"]):
                by_name[f["name"]].append((p, i))
                # What a macro names and what an operator or the end of a scope calls.
                if "$" in f["name"] or f["name"] in HIDDEN and "::" in f["path"]:
                    made[p].append((p, i))
        return by_name, made

    def meant(self, by_name, p, word):
        """Every function that a word of the file may name."""
        module, _, short = word.rpartition("::")
        if word.startswith("."):
            return [k for k in by_name[word[1:]] if "::" in self.facts[k[0]]["functions"][k[1]]["path"]]
        around = ("self", "super", "crate", "Self")
        ways = [(full.split("::")[-2:-1] or [""], full.split("::")[-1]) for alias, full in self.facts[p]["imports"] if alias in (short, "*")]
        ways = [(home[0], last) for home, last in ways] + ([(module, short)] if module else [])
        ways = self.passed_on(ways)
        found = []
        for q, i in {k for k in [*by_name[short], *(k for _, last in ways for k in by_name[last])]}:
            f = self.facts[q]["functions"][i]
            homes = {pathlib.PurePath(q).stem, pathlib.PurePath(q).parent.name, *self.names.mounted[q], *f["path"].split("::")[:-1]}
            # A child in foo/bar.rs can import its parent foo.rs through super.
            if q == f"{pathlib.PurePath(p).parent}.rs":
                homes.add("super")
            near_by = pathlib.PurePath(q).parent == pathlib.PurePath(p).parent
            if q == p or any((last == f["name"] or last == "*" and f["name"] == short)
                             and (home in homes or home in around and (near_by or pathlib.PurePath(q).name in ("standalone.rs", "lib.rs"))) for home, last in ways):
                found.append((q, i))
        return found

    def named(self, p, q, kind, text):
        """Whether this text in a file names a type of another file: by an import, or with the module before it."""
        ways = [(full.split("::")[-2:-1] or [""], full.split("::")[-1]) for alias, full in self.facts[p]["imports"] if alias == kind]
        ways = [(home[0], last) for home, last in ways] + [(home, kind) for home in re.findall(rf"\b(\w+)::{kind}\b", text)]
        homes = {pathlib.PurePath(q).stem, pathlib.PurePath(q).parent.name, *self.names.mounted[q]} - {"src"}
        return any(last == kind and home in homes for home, last in self.passed_on(ways))

    def passed_on(self, ways):
        """With what the modules of these names import themselves: `arch::syscall` is `arch::syscall::syscall`."""
        ways, at = list(ways), 0
        while at < len(ways):
            home, last = ways[at]
            at += 1
            for alias, full in self.imports_of(home) if home and last != "*" else ():
                if alias in (last, "*"):
                    *rest, name = full.split("::")
                    way = (rest[-1] if rest else "", last if name == "*" else name)
                    if way[0] and way not in ways:
                        ways.append(way)
        return ways

    def imports_of(self, module):
        if not hasattr(self, "_imports"):
            self._imports = collections.defaultdict(list)
            for p, fact in self.facts.items():
                for name in {pathlib.PurePath(p).stem, *self.names.mounted[p]}:
                    self._imports[name] += fact["imports"]
        return self._imports[module]

    def reached(self, path, name):
        """Every function that this one may call in its unit, by name: too many rather than too few."""
        by_name, made = self.index(frozenset(p for unit in self.shipped(path) for p in self.names.members[unit]))
        todo, seen, files = [k for k in by_name[name] if k[0] == path], set(), set()
        while todo:
            key = todo.pop()
            if key in seen:
                continue
            seen.add(key)
            if key[0] not in files:
                files.add(key[0])
                todo += made[key[0]]
            for word in self.facts[key[0]]["functions"][key[1]]["mentions"]:
                todo += self.meant(by_name, key[0], word)
        return seen

    def trusted(self, path, name, kinds):
        """What the function rests on that nobody proved."""
        found = set()
        for p, i in self.reached(path, name):
            fact = self.facts[p]
            f = fact["functions"][i]
            if "$" in f["symbol"]:
                continue  # The macro of an entry; what it declares is an entry too.
            if f["symbol"]:
                if f["symbol"].startswith("__test_"):
                    continue  # Of a build for tests only.
                if kinds.get(f["symbol"]) not in ("safe", "plain"):
                    found.add(f"C symbol {f['symbol']}")
                continue
            assumed = {r["function"] for r in fact["rows"] if r["function"] is not None
                       and r["kind"] in ("assume", "admit", "tracked-assume-new", "assume-new")}
            for row in fact["rows"]:
                if row["function"] != i or not self.shipped(p, row["cfg"]):
                    continue
                if row["kind"] in ("unsafe-fn", "asm", "unchecked-attribute") or \
                        row["kind"] == "unsafe-block" and registers_only(self.text[p], row):
                    continue
                state = self.ledger.status(row, fact["functions"], assumed, p, self.names)
                if state != self.ledger.PROVEN:
                    found.add(f"{p.removeprefix('crates/')}:{f['path']}")
        return found


def table(changed=None):
    import ledger
    source, errors, rows = Source(ledger, changed), [], []
    kinds = entries(source.text[PLACE])
    defined, linked, others = (collections.defaultdict(set) for _ in range(3))
    for path, text in source.text.items():
        if path == PLACE:
            continue
        for macro, into in (("defined", defined), ("linked", linked)):
            for name in named(text, macro):
                if name not in kinds:
                    errors.append(f"{path}: {macro}! {{ {name} }} has no entry")
                into[name].add(path)
        for f in source.facts[path]["functions"]:
            if f["symbol"] in kinds:
                others[f["symbol"]].add(path)
    pending = {tuple(line.split("\t")) for line in (ROOT / PENDING).read_text().splitlines()[1:]}
    left = {(name, path) for name, paths in others.items() for path in paths}
    errors += [f"{path}: declares {name}, which has an entry in {PLACE}" for name, path in sorted(left - pending)]
    errors += [f"{PENDING}: {name} in {path} is done, remove the line" for name, path in sorted(pending - left)]
    for name, kind in sorted(kinds.items()):
        owners = {p for p, fact in source.facts.items() if name in fact["symbols"] and source.shipped(p)}
        places = defined[name]
        if len(places) != 1:
            errors.append(f"{name}: `defined!` in {len(places)} places")
            continue
        place = next(iter(places))
        uses = [cfg for macro, around, cfg in source.facts[place]["uses"] if macro == "defined" and not around]
        # The scanner visits invocations in source order. A different
        # defined! in the same file cannot supply a missing architecture.
        groups = re.findall(r"^defined! \{([^}]*)\}", plain_text(source.text[place]), re.M)
        if len(groups) != len(uses):
            raise SystemExit(f"{place}: cannot match every defined! to its configuration")
        everywhere = collections.defaultdict(set)
        for group, cfg in zip(groups, uses, strict=True):
            count = group.split().count(name)
            if not count:
                continue
            for unit, arches in source.shipped(place, cfg).items():
                if arches & everywhere[unit] or count > 1 and arches:
                    errors.append(f"{place}: `defined!` for {name} is compiled twice in {unit}")
                everywhere[unit] |= arches
        needed = {unit: set().union(*(arches for u, _, arches in source.units if u == unit))
                  for unit in source.shipped(place)}
        if not needed or everywhere != needed:
            errors.append(f"{place}: `defined!` for {name} is not compiled in every build")
        if not any(set(source.shipped(p)) & set(everywhere) for p in owners):
            errors.append(f"{name}: `defined!` in {place}, but the symbol is made in {sorted(owners)}")
        rests = source.trusted(place, name, kinds)
        if kind == "plain" and rests:
            errors.append(f"{name}: called plain, but it may reach {', '.join(sorted(rests))}")
        users = {unit for path in linked[name] for unit in source.shipped(path)}
        rows.append((name, kind, place.removeprefix("crates/"), " ".join(sorted(users)) or "-", " ".join(sorted(rests)) or "-"))
    if errors:
        raise SystemExit("\n".join(errors))
    declared = {f["symbol"] for fact in source.facts.values() for f in fact["functions"] if f["symbol"]}
    inside = {n for n in declared if n in source.names.owner} | set(kinds)
    return "".join("\t".join(row) + "\n" for row in (COLUMNS, *rows)), \
        f"{len(kinds)} of {len(inside)} functions between units have an entry; {len(pending)} other declarations of them are left"


def archive(path, nm):
    """The object that defines each name is the only one, and the callers leave it undefined."""
    kinds = entries((ROOT / PLACE).read_text())
    run = subprocess.run([nm, "-A", path], text=True, capture_output=True, check=True)
    definitions, weak = collections.defaultdict(list), set()
    for line in run.stdout.splitlines():
        fields = line.rsplit(":", 1)
        parts = fields[1].split()
        kind, symbol = parts[-2:]
        if symbol in kinds and kind != "U":
            if kind not in {"T", "W"}:
                raise SystemExit(f"{fields[0]}: {symbol} is no function ({kind})")
            definitions[symbol].append(fields[0])
            if kind == "W":
                weak.add(symbol)
    for name in kinds:
        if len(definitions[name]) != 1:
            raise SystemExit(f"{name}: defined by {sorted(definitions[name])}")
    print(f"{len(kinds)} functions have one definition each in {path}; "
          f"a program may replace {', '.join(sorted(weak)) or 'none'}")


# File, correct text, wrong text, what the check has to say.
WRONG = [
    ("crates/velc-c/src/math.rs", "linked! { expm1 expm1f }",
     'linked! { expm1f }\nunsafe extern "C" { fn expm1(x: f64) -> f64; }', "declares expm1, which has an entry"),
    ("crates/velc-c/src/math.rs", "linked! { expm1 expm1f }",
     'linked! { expm1f }\nunsafe extern "C" { #[link_name = "expm1"] fn other(x: f64) -> f64; }', "declares expm1, which has an entry"),
    ("crates/velc-c/src/math.rs", "linked! { expm1 expm1f }",
     'linked! { expm1f }\nunsafe extern "C" { pub safe fn expm1(x: f64) -> f64; }', "declares expm1, which has an entry"),
    ("crates/velc-c/src/math.rs", "linked! { expm1 ", "linked! { cbrt ", "linked! { cbrt } has no entry"),
    ("crates/velc-c/src/math.rs", "defined! { exp }", "", "exp: `defined!` in 0 places"),
    ("crates/velc-c/src/math.rs", "//!", '#![cfg(target_arch = "x86_64")]\n//!', "`defined!` for exp is not compiled in every build"),
    ("crates/velc-c/src/math.rs", "defined! { exp }", "defined! { exp }\ndefined! { exp }", "`defined!` for exp is compiled twice"),
    ("crates/velc-c/src/math.rs", "defined! { exp }", '#[cfg(target_arch = "x86_64")]\ndefined! { exp }', "is not compiled in every build"),
    ("crates/velc-c/src/math.rs", "defined! { expf }", '#[cfg(target_arch = "aarch64")]\ndefined! { expf }', "`defined!` for expf is not compiled in every build"),
    ("crates/velc-c/src/math.rs", "linked! { expm1 ", "defined! { expm1 }\nlinked! { ", "expm1: `defined!` in 2 places"),
    # The function is safe for rustc, but something that it calls is not proven.
    ("crates/velc-math/src/sqrt.rs", "    if unchanged64(x.to_bits()) {",
     "    if unsafe { (&raw const x).read() } == 1.0 {", "sqrt: called plain, but it may reach velc-math/src/sqrt.rs:root64"),
]
# A definition that rustc has to refuse beside its entry: type, ABI, safety.
REFUSED = [
    'pub extern "C" fn sqrt(x: f64) -> f64 { x }',
    'pub extern "C" fn sqrt(x: f32) -> f64 { x as f64 }',
    "pub fn sqrt(x: f64) -> f64 { x }",
    'pub unsafe extern "C" fn sqrt(x: f64) -> f64 { x }',
]


def wrong():
    from unittest.mock import patch

    # Two archive members can have the same name in nm's output.
    rows = [f"fixture.a:same.o:0000 T {name}\n" for name in entries((ROOT / PLACE).read_text())]
    with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0, "".join(rows))):
        archive("fixture.a", "nm")
    with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0, "".join([*rows, rows[0]]))):
        try:
            archive("fixture.a", "nm")
        except SystemExit as error:
            if str(error) != f"{rows[0].split()[-1]}: defined by ['fixture.a:same.o', 'fixture.a:same.o']":
                raise
        else:
            raise SystemExit("accepted a duplicate archive definition with the same member name")
    for path, right, other, expected in WRONG:
        text = (ROOT / path).read_text()
        if text.count(right) != 1:
            raise SystemExit(f"{path}: {right!r} is stale")
        try:
            table({path: text.replace(right, other)})
        except SystemExit as error:
            if expected in str(error):
                continue
            raise SystemExit(f"{path}: {other!r} was refused for another reason: {error}")
        raise SystemExit(f"{path}: {other!r} was accepted")
    with tempfile.TemporaryDirectory() as scratch:
        # Exercise the exported macros from a different crate, as in the library.
        library = pathlib.Path(scratch) / "libentries.rlib"
        subprocess.run(["rustc", "--crate-name", "entries", "--crate-type", "rlib", "--edition", "2024",
                        "-o", str(library), str(ROOT / PLACE)], cwd=ROOT, check=True)
        for definition in REFUSED:
            file = pathlib.Path(scratch) / "one.rs"
            file.write_text(f'#![no_std]\nuse entries::defined;\n{definition}\ndefined! {{ sqrt }}\n')
            run = subprocess.run(["rustc", "--crate-type", "lib", "--edition", "2024", "--extern", f"entries={library}", "--emit", "metadata", "-o", f"{scratch}/one", str(file)],
                                 cwd=ROOT, text=True, capture_output=True)
            if (run.returncode == 0) != (definition is REFUSED[0]) or run.returncode and "E0308" not in run.stderr:
                raise SystemExit(f"rustc on {definition!r}: {run.stderr or 'accepted'}")
    print(f"{len(WRONG) + len(REFUSED)} wrong versions were refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--wrong", action="store_true")
    parser.add_argument("--archive")
    parser.add_argument("--nm", default="nm")
    args = parser.parse_args()
    if args.archive:
        return archive(args.archive, args.nm)
    if args.wrong:
        return wrong()
    text, summary = table()
    if args.check:
        if (ROOT / TABLE).read_text() != text:
            raise SystemExit(f"{TABLE} is out of date; run verification/contracts.py")
    else:
        (ROOT / TABLE).write_text(text)
    print(summary)


if __name__ == "__main__":
    main()
