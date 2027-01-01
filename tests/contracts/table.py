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
import posixpath
import re
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "tools/ledger"), str(ROOT / "verification")]
import ledger  # noqa: E402
from rust_text import mask  # noqa: E402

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
    """The checks the native runner builds: {(unit/name, target): file}."""
    cfg = re.compile(r"#\s*!?\s*\[\s*cfg\s*\((.*?)\)\s*\]", re.S)
    check = re.compile(r"^((?:[ \t]*#\s*\[[^\]]*\]\s*)*)[ \t]*check!\((\w+),", re.M)
    fixed = {name for name, on in ledger.KNOWN.items() if on}
    targets = {f'target_arch="{arch}"' for arch in ledger.ARCHES}
    # run.py uses rustc with the default profile, not --test or velc_sse2.
    flags = ledger.KNOWN.keys() | targets | {"test", "velc_sse2"}
    found = {}
    for path in sorted((HERE / "checks").glob("*.rs")):
        text = path.read_text()
        unit, source = re.match(r"//! hooks: (\S+) (\S+)\n", text).groups()
        text = mask(text, literals=False)
        code = mask(text)
        # Other spellings of an identifier or a space are valid Rust, but not read here.
        if not code.isascii() or "r#" in code:
            raise SystemExit(f"{path.name}: raw identifier or non-ASCII code")
        inner = text[:re.match(r"(?:\s*#\s*!\s*\[[^\]]*\])*", code).end()]
        declarations = list(check.finditer(code))
        starts = {m.start(2) - len("check!(") for m in declarations}
        depth = 0
        for token in re.finditer(r"\bcheck\s*!|[(){}\[\]]", code):
            if token[0].startswith("check"):
                if depth or token.start() not in starts:
                    raise SystemExit(f"{path.name}: check! must be a top-level declaration")
            else:
                depth += (token[0] in "({[") - (token[0] in ")}]")
        for match in declarations:
            key = f"{unit}/{match[2]}"
            attrs = text[match.start(1):match.end(1)]
            if code[:match.start()].rstrip().endswith("]") and code[:match.start()].strip() != code[:len(inner)].strip():
                raise SystemExit(f"{key}: an attribute that the index does not read")
            preds = [ledger.parse(p) for p in cfg.findall(inner + attrs)]
            if "cfg_attr" in inner + attrs or any(ledger.atoms(p) - flags for p in preds):
                raise SystemExit(f"{key}: unsupported check configuration")
            for arch in ledger.ARCHES:
                if any(source.endswith(f"_{other}.rs") for other in ledger.ARCHES if other != arch):
                    continue
                if not all(ledger.holds(p, fixed | {f'target_arch="{arch}"'}) for p in preds):
                    continue
                if (key, arch) in found:
                    raise SystemExit(f"{key}: twice on {arch}")
                found[key, arch] = path
    return found


def targets(target):
    return ledger.ARCHES if target in ("common", "both") else (target,)


def coverage_errors(table, exists):
    used, errors = set(), []
    for (place, target), (_, checks, _) in table.items():
        name = place.rpartition(".rs:")[2].rsplit("::", 1)[-1]
        for check in checks.split():
            for arch in targets(target):
                key = check, arch
                used.add(key)
                if key not in exists:
                    errors.append(f"{place}: {check} is not run on {arch}")
                elif not re.search(rf"\b{re.escape(name)}\b", exists[key].read_text()):
                    errors.append(f"{place}: {check} does not name it on {arch}")
    errors += [f"{check}: a check the table does not know on {arch}" for check, arch in sorted(exists.keys() - used)]
    return errors


class Source:
    def __init__(self):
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
            parts = self.whole(path, function["contract"], function["path"].rpartition("::")[0])
            self.contracts[place, target] = [re.sub(r'# \[doc = "(?:[^"\\]|\\.)*"\] ', "", p) for p in parts]

    def whole(self, path, text, scope=""):
        """The contract, then every specification it needs, each once."""
        parts, todo, seen = [text], [(path, text, scope)], set()
        while todo:
            path, text, scope = todo.pop(0)
            # Its own name may be that of a specification elsewhere.
            for word in NAME.findall(re.sub(r"\bfn \w+", "fn", text)):
                near = self.specs(path, scope, re.sub(r"\s+", "", word).split("::"))
                for p, g in near:
                    if (p, g["path"], g["digest"]) not in seen:
                        seen.add((p, g["path"], g["digest"]))
                        parts.append(g["contract"])
                        todo.append((p, g["contract"], g["path"].rpartition("::")[0]))
        return [parts[0], *sorted(parts[1:])]

    def specs(self, path, scope, parts):
        # What the file means is there in every unit that includes the file.
        units = [files for files in self.names.members.values() if path in files]
        crate = path.split("/")[1]
        names = self.names.of(path)["fn"]

        def candidates(name):
            return [(p, g) for p, g in names.get(name, [])
                    if g["ghost"] and g["contract"] and all(p in files for files in units)]

        near = candidates(parts[-1].removeprefix("."))
        old = [x for x in near if x[0] == path] or [x for x in near if x[0].split("/")[1] == crate] or near
        fact = self.names.facts[path]
        # Only a directly declared, unconditional mount is enough to discard a
        # homonym. Imports are recorded without scope, so they can rule that out.
        lead = parts[1:] if parts[0] == "self" else parts
        if len(lead) != 2:
            return old
        module, name = lead
        around = scope.split("::") if scope else []
        places = [(file, cfg) for alias, file, at, cfg in fact["modules"] if alias == module and at == around]
        local = [(p, g) for p, g in near if p == path and g["path"] == "::".join([*around, *lead])]
        if len(places) == 1 and places[0][0] and not places[0][1] and not around and not local \
                and not any(alias == module for alias, _ in fact["imports"]):
            mount = posixpath.normpath(f"{path.rpartition('/')[0]}/{places[0][0]}")
            exact = [(p, g) for p, g in near if p == mount and g["path"] == name and not g["cfg"]]
            if len(exact) == 1:
                return exact
        # shortcut: nested mounts, imports and receiver types keep the old
        # candidates until their lexical scope and build predicates are known.
        return old + [x for x in local if x not in old]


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
    checks = {name for name, _ in exists}
    expected = Counter(f"{u}\t{command} {{unit}}" for u in {c.split('/')[0] for c in checks})
    sequences = {"execpath": "sequences/exec_no_memory", "search": "sequences/search_refuses"}
    available = checks | {f"sequences/{n}" for n in re.findall(r"^check!\((\w+),", (HERE / "sequences.rs").read_text(), re.M)}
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
    errors += coverage_errors(table, exists)
    errors += [f"{' '.join(k)}: needs a check or a reason, not both" for k, (_, c, why) in table.items() if bool(c) == bool(why)]
    errors += mutation_rows(TESTS.read_text(), exists)
    # A row whose places name no program would compare nothing.
    programs = [str(p.relative_to(ROOT)) for p in (ROOT / "tests").rglob("*.c") if "aarch64" not in p.relative_to(ROOT).parts
                and re.search(r"^(?:int|void)\s+main\s*\(|\bint main\s*\(", p.read_text(errors="replace"), re.M)]
    for unit, places in re.findall(r"^([\w-]+)\ttest\tpython3 tests/aarch64/project/run\.py .*?((?: tests/\S*)*)$", TESTS.read_text(), re.M):
        errors += [f"{TESTS.name}: {unit}: no program in {p}" for p in places.split() if not any(p in name for name in programs)]
    for name, path, right, _, target, *_ in (l.split("\t") for l in (HERE / "wrong.tsv").read_text().splitlines()[1:]):
        file = next((p for p in (ROOT / path, HERE / "checks" / path, HERE / path) if p.exists()), None)
        if not name.startswith("sequences/"):
            errors += [f"wrong.tsv: {name} is not run on {arch}" for arch in targets(target) if (name, arch) not in exists]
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
    counts = ", ".join(f"{a}: {sum(arch == a for _, arch in exists)}" for a in ledger.ARCHES)
    print(f"{len(table)} contracts of functions: {run} assigned ({said} have an ensures), {len(table) - run} not; "
          f"checks by target: {counts}; {len(source.types)} types")
    if errors:
        print("\n".join(errors), file=sys.stderr)
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
