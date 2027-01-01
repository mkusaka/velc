#!/usr/bin/env python3
"""The table of the contracts that Verus believes, and which check runs each.

usage: table.py --check           fail if a contract is missing, changed or checked by nothing that exists
       table.py                   write docs/porting/checks/pbt.tsv; new functions get a line without a decision
       table.py --renew PLACE...  after reading a changed contract and its check: accept it
       table.py --show PLACE...   print contracts with the specifications that they name

contracts.tsv has one line for each `external_body` function of crates/ and target:
place, target, digest of the contract, check (or nothing), why there is none. The digest is
that of the signature with `requires` and `ensures` and of every `spec fn` of velc that
these name, directly or not. The predicates of the checks are written by hand, so a
changed digest stops the CI until somebody has compared the two.
"""
import argparse
from collections import Counter
import hashlib
import pathlib
import re
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TABLE = HERE / "contracts.tsv"
RESULT = ROOT / "docs/porting/checks/pbt.tsv"
TESTS = ROOT / "verification/mutation-tests.tsv"
FORWARDS = {"runtime": "velc-base/open_named_file velc-base/own_errno_word",
            "stdio": "core/loaded_byte core/zero_or_key",
            "velc-c": "velc-base/open_named_file velc-base/own_errno_word velc-thread/rwlock_objects"}
HEAD = ["place", "target", "contract", "check", "why not"]
NAME = re.compile(r"((?:\. *|(?:[A-Za-z_]\w* *:: *)*)\$?[A-Za-z_]\w*) *(?:::< [^()]*> *)?\(")


def read():
    lines = [l.split("\t") for l in TABLE.read_text().splitlines()] if TABLE.exists() else [HEAD]
    if lines[0] != HEAD or any(len(l) != len(HEAD) for l in lines):
        raise SystemExit(f"{TABLE.name}: every line needs {len(HEAD)} columns")
    rows = {}
    for place, target, *fields in lines[1:]:
        if (place, target) in rows:
            raise SystemExit(f"{TABLE.name}: duplicate contract: {place} {target}")
        rows[place, target] = fields
    return rows


def written():
    """The checks that exist: {unit/name: file}."""
    found, seen = {}, set()
    for path in sorted((HERE / "checks").glob("*.rs")):
        text = path.read_text()
        unit = re.match(r"//! hooks: (\S+) (\S+)\n", text)
        for arch, name in re.findall(r'^(?:#\[cfg\(target_arch = "(aarch64|x86_64)"\)\]\s*)?^\s*check!\((\w+),', text, re.M):
            key = f"{unit[1]}/{name}"
            variants = {(key, a) for a in ([arch] if arch else ["aarch64", "x86_64"])}
            if variants & seen or found.setdefault(key, path) != path:
                raise SystemExit(f"{key}: twice")
            seen.update(variants)
    return found


class Source:
    def __init__(self):
        sys.path.insert(0, str(ROOT / "tools/ledger"))
        import ledger
        files = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "crates").rglob("*.rs"))
        facts = ledger.scan(ROOT, files)
        units = ledger.units()
        ways, mounted = ledger.reach(facts, units, ROOT, imported=True)
        self.names = ledger.Names(facts, ways, mounted)
        self.contracts, self.types = {}, set()
        rows = [r for r in ledger.ledger(facts, units) if r["kind"] == "external-body"]
        for row in rows:
            place, target = ledger.place_of(row), row["arch"]
            path = row["_place"][0]
            line = [r for r in facts[path]["rows"] if (r["line"], r["column"]) == row["_place"][1:] and r["kind"] == "external-body"][0]
            function = facts[path]["functions"][line["function"]] if line["function"] is not None else None
            if function is None or function["path"] != row["function"]:
                self.types.add(place)
                continue
            if (place, target) in self.contracts:
                raise SystemExit(f"{place}: two of them for {target}")
            parts = self.whole(path, function["contract"])
            self.contracts[place, target] = [re.sub(r'# \[doc = "(?:[^"\\]|\\.)*"\] ', "", p) for p in parts]

    def whole(self, path, text):
        """The contract, then every specification it needs, each once."""
        parts, todo, seen = [text], [(path, text)], set()
        while todo:
            path, text = todo.pop(0)
            # Its own name may be that of a specification elsewhere.
            for word in NAME.findall(re.sub(r"\bfn \w+", "fn", text)):
                near = self.specs(path, re.sub(r"\s+", "", word).split("::"))
                for p, g in near:
                    if (p, g["path"], g["digest"]) not in seen:
                        seen.add((p, g["path"], g["digest"]))
                        parts.append(g["contract"])
                        todo.append((p, g["contract"]))
        return [parts[0], *sorted(parts[1:])]

    def specs(self, path, parts):
        # What the file means is there in every unit that includes the file.
        units = [files for files in self.names.members.values() if path in files]
        crate = path.split("/")[1]
        names = self.names.of(path)["fn"]

        def candidates(name):
            return [(p, g) for p, g in names.get(name, [])
                    if g["ghost"] and g["contract"] and all(p in files for files in units)]

        imports = {tuple(full.split("::") + parts[1:]) for alias, full in self.names.facts[path]["imports"]
                   if alias == parts[0] and not parts[0].startswith(".")}
        if len(parts) > 1 or imports:
            exact = []
            for full in imports or {tuple(parts)}:
                for p, g in candidates(full[-1]):
                    folder = pathlib.PurePosixPath(p)
                    tail = tuple(g["path"].split("::"))
                    if tail[-1] != full[-1]:
                        continue
                    if full[0] == "self" and full[1:] == tail and p == path:
                        exact.append((p, g))
                        continue
                    relative = full[0] in {"self", "super", "crate"}
                    lead = full[1:] if relative else full
                    if len(lead) <= len(tail) or relative and folder.parts[1] != crate:
                        continue
                    homes = self.names.mounted.get(p, set()) | {folder.stem}
                    base = (folder.parts[1].replace("-", "_"), *folder.parts[3:-1])
                    paths = [(*base, home, *tail) for home in homes]
                    if folder.stem in {"lib", "standalone", "mod"}:
                        paths.append((*base, *tail))
                    if any(lead == s[-len(lead):] for s in paths):
                        exact.append((p, g))
            if exact:
                return exact
            # Shortcut: unresolved re-exports and receiver types keep the prior broad lookup.
        near = candidates(parts[-1].removeprefix("."))
        return ([x for x in near if x[0] == path] or [x for x in near if x[0].split("/")[1] == crate] or near)


def digest(parts):
    return hashlib.sha256("\n".join(re.sub(r"\s", "", p) for p in parts).encode()).hexdigest()[:12]


def silent(parts):
    """Whether the contract says nothing about the result."""
    return " ensures " not in f" {parts[0]} "


def result(table, types, contracts):
    """The lines for the ledger."""
    lines = {(place, "", "not-executable", "a type: it has no body and no contract of its own") for place in types}
    for (place, target), (_, check, why) in table.items():
        words = "no ensures; the check follows the words beside the function" if silent(contracts[place, target]) else ""
        lines.update((place, c, "ok", words) for c in check.split())
        if not check:
            lines.add((place, "", "not-executable", why))
    checked = {l[0] for l in lines if l[1]}
    lines = [l for l in lines if l[1] or l[0] not in checked]
    return "place\ttool\tcheck\tresult\tnote\n" + "".join(f"{p}\tpbt\t{c}\t{r}\t{n}\n" for p, c, r, n in sorted(lines))


def mutation_rows(text, exists):
    """Each unit runs its own checks once, in addition to the named exceptions."""
    runner = "tests/contracts/run.py"
    command = f"test\tpython3 {runner} --verus {{verus}} --lib {{velc}} --out {{out}}/contracts --tree {{tree}} --most 200"
    expected = Counter(f"{u}\t{command} {{unit}}" for u in {c.split('/')[0] for c in exists})
    sequences = {"execpath": "sequences/exec_no_memory", "search": "sequences/search_refuses"}
    available = set(exists) | {f"sequences/{n}" for n in re.findall(r"^check!\((\w+),", (HERE / "sequences.rs").read_text(), re.M)}
    errors = []
    for unit, checks in (FORWARDS | sequences).items():
        expected[f"{unit}\t{command} {checks}"] += 1
        if missing := set(checks.split()) - available:
            errors.append(f"{unit}: unknown checks {sorted(missing)}")
    actual = Counter(line for line in text.splitlines() if runner in line and not line.startswith("#"))
    return errors + [f"{TESTS.name}: expected {expected[row]}, found {actual[row]}: {row}"
                     for row in sorted(expected.keys() | actual.keys()) if expected[row] != actual[row]]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--renew", nargs="+", default=[])
    parser.add_argument("--show", nargs="+", default=[])
    args = parser.parse_args()
    source, table, errors = Source(), read(), []
    for place in args.show:
        for key, parts in source.contracts.items():
            if place in key[0]:
                print(*key, digest(parts), *parts, "", sep="\n")
    if args.show:
        return 0
    for key in sorted(table.keys() - source.contracts.keys()):
        errors.append(f"{' '.join(key)}: no such contract")
    for key, parts in source.contracts.items():
        now = digest(parts)
        line = table.get(key)
        if line is None:
            if not args.check:
                table[key] = [now, "", ""]
            errors.append(f"{' '.join(key)}: missing")
        elif line[0] != now:
            if key[0] in args.renew or not line[0]:
                line[0] = now
            else:
                errors.append(f"{' '.join(key)}: the contract changed; compare it with {line[1] or 'the reason'}:\n    " + "\n    ".join(parts))
    exists = written()
    used = {c for _, check, _ in table.values() for c in check.split()}
    errors += [f"{c}: in the table, but no such check" for c in sorted(used - exists.keys())]
    errors += [f"{c}: a check that the table does not know" for c in sorted(exists.keys() - used)]
    for key, (_, check, _) in table.items():
        name = re.sub(r".*::", "", key[0].rpartition(".rs:")[2])
        errors += [f"{' '.join(key)}: {c} does not name it" for c in check.split() if c in exists and not re.search(rf"\b{name}\b", exists[c].read_text())]
    errors += [f"{' '.join(k)}: needs a check or a reason, not both" for k, (_, c, why) in table.items() if bool(c) == bool(why)]
    errors += mutation_rows(TESTS.read_text(), exists)
    # A row whose places name no program would compare nothing.
    programs = [str(p.relative_to(ROOT)) for p in (ROOT / "tests").rglob("*.c") if "aarch64" not in p.relative_to(ROOT).parts
                and re.search(r"^(?:int|void)\s+main\s*\(|\bint main\s*\(", p.read_text(errors="replace"), re.M)]
    for unit, places in re.findall(r"^([\w-]+)\ttest\tpython3 tests/aarch64/project/run\.py .*?((?: tests/\S*)*)$", TESTS.read_text(), re.M):
        errors += [f"{TESTS.name}: {unit}: no program in {p}" for p in places.split() if not any(p in name for name in programs)]
    for name, path, right, *_ in (l.split("\t") for l in (HERE / "wrong.tsv").read_text().splitlines()[1:]):
        file = next((p for p in (ROOT / path, HERE / "checks" / path, HERE / path) if p.exists()), None)
        if name not in exists and not name.startswith("sequences/"):
            errors.append(f"wrong.tsv: no such check: {name}")
        if file is None or file.read_text().count(right.encode().decode("unicode_escape")) != 1:
            errors.append(f"wrong.tsv: {name}: {path} does not have this once: {right}")
    if not args.check:
        TABLE.write_text("".join("\t".join(l) + "\n" for l in [HEAD, *([*k, *v] for k, v in sorted(table.items()))]))
    text = result(table, source.types, source.contracts) if not table.keys() ^ source.contracts.keys() else ""
    if not errors and not args.check:
        RESULT.write_text(text)
    elif not errors and RESULT.read_text() != text:
        errors.append(f"{RESULT.name} is out of date; run table.py, then tools/ledger/ledger.py")
    run = sum(bool(c) for _, c, _ in table.values())
    said = sum(bool(c) and not silent(source.contracts[k]) for k, (_, c, _) in table.items() if k in source.contracts)
    print(f"{len(table)} contracts of functions: {run} run by {len(exists)} checks ({said} have an ensures), {len(table) - run} not; {len(source.types)} types")
    if errors:
        print("\n".join(errors), file=sys.stderr)
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
