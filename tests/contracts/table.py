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
HEAD = ["place", "target", "contract", "check", "why not"]
NAME = re.compile(r"(\$?[A-Za-z_]\w*) *(?:::< [^()]*> *)?\(")


def read():
    lines = [l.split("\t") for l in TABLE.read_text().splitlines()] if TABLE.exists() else [HEAD]
    if lines[0] != HEAD or any(len(l) != len(HEAD) for l in lines):
        raise SystemExit(f"{TABLE.name}: every line needs {len(HEAD)} columns")
    return {(l[0], l[1]): l[2:] for l in lines[1:]}


def written():
    """The checks that exist: {unit/name: file}."""
    found = {}
    for path in sorted((HERE / "checks").glob("*.rs")):
        text = path.read_text()
        unit = re.match(r"//! hooks: (\S+) (\S+)\n", text)
        for name in re.findall(r"^\s*check!\((\w+),", text, re.M):
            if found.setdefault(f"{unit[1]}/{name}", path) != path:
                raise SystemExit(f"{unit[1]}/{name}: twice")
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
            for name in NAME.findall(re.sub(r"\bfn \w+", "fn", text)):
                # What the file means is there in every unit that includes the file.
                units = [files for files in self.names.members.values() if path in files]
                near = [(p, g) for p, g in self.names.of(path)["fn"].get(name, [])
                        if g["ghost"] and g["contract"] and all(p in files for files in units)]
                crate = path.split("/")[1]
                near = ([x for x in near if x[0] == path] or [x for x in near if x[0].split("/")[1] == crate] or near)
                for p, g in near:
                    if (p, g["path"], g["digest"]) not in seen:
                        seen.add((p, g["path"], g["digest"]))
                        parts.append(g["contract"])
                        todo.append((p, g["contract"]))
        return [parts[0], *sorted(parts[1:])]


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


def owners(text, exists):
    """What is wrong with the units that the rows of the mutation tests name."""
    with_checks, asked, errors = {c.split("/")[0] for c in exists}, set(), []
    for unit, command in re.findall(r"^([\w-]+)\ttest\tpython3 tests/contracts/run\.py (.*)$", text, re.M):
        # The units that only forward to a moved one name its checks.
        if unit not in with_checks | {"runtime", "velc-c"}:
            errors.append(f"{TESTS.name}: {unit}: no such unit with checks")
        for check in re.sub(r"--\S+ \S+", "", command).split():
            if check == "{unit}":
                asked.add(unit)
            elif check not in exists and not check.startswith("sequences/"):
                errors.append(f"{TESTS.name}: {unit}: no such check: {check}")
    errors += [f"{u}: has checks, but {TESTS.name} does not run them" for u in sorted(with_checks - asked)]
    return errors + [f"{u}: has no check, but {TESTS.name} asks for them" for u in sorted(asked - with_checks)]


def test():
    """A row of a unit that does not exist would never be selected."""
    text, exists = TESTS.read_text(), written()
    row = r"(?m)^search(\ttest\t.* sequences/search_refuses)$"
    wrong, count = re.subn(row, r"serach\1", text)
    # Without a name, the row asks for all checks.
    everything = text + "serach\ttest\tpython3 tests/contracts/run.py --most 200\n"
    return count != 1 or bool(owners(text, exists)) or not owners(wrong, exists) or not owners(everything, exists)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--renew", nargs="+", default=[])
    parser.add_argument("--show", nargs="+", default=[])
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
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
    errors += owners(TESTS.read_text(), exists)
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
