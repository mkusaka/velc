#!/usr/bin/env python3
"""Trial: audit entry body queries from the pinned Verus --log smt output.

An existential is checked by refuting its negation in the original ambient
axioms. A separate probe requires a reachable violation when existing return
obligations become false. Unknown results are never counted as witnesses.
"""
import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import redirect_stdout
import csv
import json
import os
import platform
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
TOKEN = re.compile(r';[^\n]*|"(?:""|[^"\n])*"|\|[^|\n]*\||[()]|[^\s();"|]+')
DEF = ";; Function-Def "
LABEL = "%%location_label%%"
FUEL = ["assert", "fuel_defaults"]
PIN = "fb5279106582f89d3b3124a4650f55c31780443c"


def commands(text):
    """Return each top-level form with its leading comments, in input order."""
    stack, comments, out, end = [], [], [], 0
    for match in TOKEN.finditer(text):
        if text[end:match.start()].strip():
            raise ValueError("unrecognized SMT token")
        word = match[0]
        end = match.end()
        if word.startswith(";"):
            if not stack:
                comments.append(word.strip())
        elif word == "(":
            stack.append([])
        elif word == ")" and stack:
            form = stack.pop()
            if stack:
                stack[-1].append(form)
            else:
                out.append((comments, form))
                comments = []
        elif stack:
            stack[-1].append(word)
        else:
            raise ValueError("expected an SMT command")
    if stack or text[end:].strip():
        raise ValueError("incomplete SMT command")
    return out


def smt(form):
    if isinstance(form, str):
        return form
    return "(" + " ".join(map(smt, form)) + ")"


def conjunction(terms):
    return ["and", *terms] if terms else "true"


def words(form):
    if isinstance(form, str):
        yield form
    else:
        for term in form:
            yield from words(term)


def existence(decls, terms, try_zero=()):
    conj = conjunction(terms)
    any_value = ["exists", decls, conj] if decls else conj
    simple = [(n, t) for n, t in decls if n in try_zero and t in ("Int", "Bool")]
    if simple:
        simple_names = {n for n, _ in simple}
        remaining = [[n, t] for n, t in decls if n not in simple_names]
        candidates = []
        for integer, boolean in (("0", "false"), ("1", "true"), ("(- 1)", "false")):
            fixed = [[n, integer if t == "Int" else boolean] for n, t in simple]
            bound = ["let", fixed, conj]
            candidates.append(["exists", remaining, bound] if remaining else bound)
        any_value = ["or", *candidates, any_value]
    return ["assert", ["not", any_value]]


def obvious_true(form):
    return form == "true" or (isinstance(form, list) and (
        (len(form) == 3 and form[0] == "=" and form[1] == form[2])
        or (form[:1] == ["and"] and all(map(obvious_true, form[1:])))))


def false_posts(form, post_labels, found):
    if not isinstance(form, list):
        return form
    if len(form) == 3 and form[0] == "=>" and isinstance(form[1], str) and form[1] in post_labels:
        found[form[1]] = form[2]
        return ["=>", form[1], "false"]
    return [false_posts(x, post_labels, found) for x in form]


def probes(scope):
    labels, first = set(), None
    local = [cmd for _, cmd in scope if cmd[:1] in (["assert"], ["declare-const"])]
    for comments, cmd in scope:
        if cmd[:1] == ["declare-const"] and cmd[1].startswith(LABEL):
            if first is None:
                first = local.index(cmd)
            if comments and comments[-1] == ";; postcondition not satisfied":
                labels.add(cmd[1])
    if not labels:
        return None
    if (first is None or FUEL not in local[:first] or local.count(FUEL) != 1
            or sum(cmd == ["check-sat"] for _, cmd in scope) != 1
            or any(cmd[:1] not in (["assert"], ["declare-const"], ["get-info"], ["set-option"], ["check-sat"])
                   for _, cmd in scope)):
        raise ValueError("unsupported body query")
    tail = [cmd for cmd in local[first:] if cmd[:1] == ["assert"]]
    if len(tail) != 1 or tail[0][1][:1] != ["not"] or local[-1] != tail[0]:
        raise ValueError("unsupported weakest precondition")
    found = {}
    mutant = false_posts(tail[0], labels, found)
    if found.keys() != labels:
        raise ValueError("missing return obligation")
    pre = [cmd[1] for cmd in local[:first] if cmd[:1] == ["assert"] and cmd != FUEL]
    params = [cmd[1:] for cmd in local[:first] if cmd[:1] == ["declare-const"]]
    free = [cmd[1:] for cmd in local if cmd[:1] == ["declare-const"]]
    pre_names = set(words(pre))
    return all(map(obvious_true, found.values())), (
        local,
        [FUEL, existence(params, pre, pre_names)],
        [*local[:-1], mutant],
        [FUEL, existence(free, [*pre, mutant[1]], pre_names)],
        # No assumption from execution: arbitrary outputs and final state.
        [*[cmd for cmd in local if cmd[:1] == ["declare-const"]],
         FUEL, *(["assert", p] for p in pre), ["assert", ["not", conjunction(list(found.values()))]]],
        # Unlike the negated existential above, UNSAT here is evidence of a
        # contradictory effective precondition under the original SMT axioms.
        [FUEL, *(["declare-const", *decl] for decl in params), *(["assert", p] for p in pre)],
        [FUEL],
    )


def plan(parsed):
    """Preserve global commands. Do not infer a function from an unlabeled query."""
    plan, scopes, group, depth = [], Counter(), [], 0
    name, location = None, None
    for comments, cmd in parsed:
        if cmd == ["push"]:
            if not depth:
                defs = [s[len(DEF):] for s in comments if s.startswith(DEF)]
                name = defs[0] if len(defs) == 1 else None
                locs = [m for c in comments if (m := re.fullmatch(r";; (.+):(\d+):\d+: \d+:\d+ \(#\d+\)", c))]
                location = (locs[0][1], int(locs[0][2])) if len(locs) == 1 else None
                group = []
            depth += 1
            if depth == 1:
                continue
        if cmd == ["pop"]:
            depth -= 1
            if not depth:
                if name is not None:
                    try:
                        tests = probes(group)
                    except (ValueError, IndexError, TypeError):
                        scopes[name] += 1
                    else:
                        if tests:
                            scopes[name] += 1
                            plan.append((name, (location, tests)))
                continue
        if depth < 0:
            raise ValueError("unmatched SMT pop")
        if depth:
            group.append((comments, cmd))
        elif cmd[:1] != ["get-info"]:
            plan.append((None, cmd))
    if depth:
        raise ValueError("unclosed SMT query")
    return plan, scopes


def solve(path, z3, names, limit):
    job, count = plan(commands(path.read_text()))
    data, chosen, query_count = [], {}, 0
    for name, form in job:
        if name is None:
            data.append(smt(form))
        elif count[name] == 1 and (names is None or name.rsplit("::", 1)[-1] in names):
            location, (trivial, tests) = form
            chosen[name] = location, trivial, len(tests)
            query_count += len(tests)
            for scope in tests:
                data.extend(["(push)", f"(set-option :timeout {limit})", *map(smt, scope),
                             "(check-sat)", "(get-info :reason-unknown)", "(pop)"])
    if not chosen:
        return {}
    run = subprocess.run([str(z3), "-smt2", "-in"], input="\n".join(data) + "\n", text=True,
                         capture_output=True, timeout=10 + query_count * limit / 1000)
    replies = run.stdout.splitlines()
    status = replies[::2]
    reason = [re.fullmatch(r'\(:reason-unknown "([^"\n]*)"\)', text) for text in replies[1::2]]
    unexpected = [line for line in run.stderr.splitlines()
                  if not re.fullmatch(r"WARNING: \(\d+,\d+\): 'if' cannot be used in patterns\.", line)]
    if (run.returncode or unexpected or len(replies) != query_count * 2 or not all(reason)
            or not set(status) <= {"sat", "unsat", "unknown"}):
        raise ValueError(f"invalid Z3 replay: {run.returncode}, {(run.stderr or run.stdout)[-400:]}")
    answers, offset = {}, 0
    for name, (location, trivial, size) in chosen.items():
        answers[name] = location, trivial, status[offset:offset+size], [m[1] for m in reason[offset:offset+size]]
        offset += size
    return answers


def exports(arch):
    """Read existing ledgers; count aliases only when one body is unambiguous."""
    inventory = defaultdict(dict)
    with (ROOT / "docs/porting/proof-map.tsv").open() as table:
        for r in csv.DictReader(table, delimiter="\t"):
            if r["arch"] == arch and any(r[k] == "proven by Verus" for k in ("safety", "result", "termination")):
                inventory[r["unit"].replace("_", "-")][r["function"]] = {r["function"]}
    with (ROOT / "docs/porting/entries.tsv").open() as table:
        for r in csv.DictReader(table, delimiter="\t"):
            unit = r["unit"].replace("_", "-")
            if r["arch"] == arch and r["kind"] == "code" and r["function"] in inventory[unit]:
                inventory[unit][r["function"]].update(n for n in r["names of the place"].split() if n != "-")
    return {u: f for u, f in inventory.items() if f}


def exported_here(name, location):
    """A unique short name is not enough to identify an ABI entry."""
    if location is None:
        return False
    file, line = location
    p = (ROOT / file).resolve()
    if not p.is_relative_to(ROOT / "crates") or not p.is_file():
        return False
    lines = p.read_text().splitlines()
    if not 1 <= line <= len(lines) or not re.search(rf'\bextern\s+"C"\s+fn\s+{re.escape(name)}\s*\(', lines[line-1]):
        return False
    for previous in reversed(lines[:line-1]):
        previous = previous.strip()
        if previous and not previous.startswith(("#[", "//")):
            break
        if previous.startswith("#[") and re.search(r"\bno_mangle\b", previous):
            return True
    return False


def capture(verus, z3, logs, arch):
    """Verify the default production units without emitting objects."""
    if platform.system() != "Linux" or platform.machine() != arch:
        raise SystemExit("capture needs the requested native Linux runner")
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(ROOT / "tools/aarch64"))
    import build

    units = {n.replace("_", "-"): (path, crate, edition) for n, path, crate, edition in build.units(None)}
    flags = [x for x in build.FLAGS if not x.startswith("--error-format=")]
    if arch == "x86_64":
        units.pop("quad", None)
        for module, unit in build.components.STATIC.items():
            units.setdefault(unit.replace("_", "-"), (f"crates/velc-{module}/src/standalone.rs", f"velc_{module}", "2024"))
        flags = [f for f in flags if f not in ("-Ctarget-feature=-outline-atomics", "-Cforce-unwind-tables=no")]
    requested = {unit: Path(directory).resolve() for unit, directory in logs.items()}
    for path in requested.values():
        if path.exists() and any(path.iterdir()):
            raise SystemExit(f"use an empty capture directory: {path.name}")
        path.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="vacuity-crates-") as work:
        crates = build.crates.of(ROOT, Path(work) / "crates", verus.parent)
        with redirect_stdout(sys.stderr):
            if crates.make(lint=False):
                raise SystemExit("normal verifier did not seal imports")
        imports = crates.imports("verus")
        cases = {unit: [x for x in crates.command(unit, "verus") if not x.startswith("--emit=")]
                 for unit in requested.keys() & crates.uses.keys()}
        for unit in requested.keys() - cases.keys():
            if unit not in units:
                raise SystemExit(f"unknown production unit: {unit}")
            path, crate, edition = units[unit]
            own = (["-Ctarget-cpu=x86-64", "-Cforce-unwind-tables=no"] if arch == "x86_64" and unit == "core"
                   else ["--no-cheating"] if arch == "x86_64" and unit == "pleval" else [])
            cases[unit] = ["--crate-name", crate, "--edition", edition, *flags, *own, *imports, path]

        def run(unit):
            dest = requested[unit]
            result = subprocess.run([str(verus), "--output-json", "--num-threads", "1", "--log", "smt",
                                     "--log-dir", str(dest), *cases[unit]], timeout=120, cwd=ROOT,
                                    env={**os.environ, "VERUS_Z3_PATH": str(z3)}, capture_output=True, text=True)
            (dest / "baseline.log").write_text(result.stderr)
            report = json.loads(result.stdout)
            (dest / "baseline.json").write_text(result.stdout)
            proof = report["verification-results"]
            if (report["verus"]["commit"] != PIN or result.returncode or not proof["success"]
                    or proof["errors"] or not proof["is-verifying-entire-crate"]):
                raise ValueError(f"baseline did not verify the complete unit {unit}")
            print(f"captured {unit}: {proof['verified']} verification units", file=sys.stderr, flush=True)

        with ThreadPoolExecutor(4) as pool:
            list(pool.map(run, sorted(cases)))
        crates.imports("verus")


def verdict(row):
    baseline, pre, false, reach, _, feasible, ambient = row
    if baseline != "unsat":
        return "baseline not proved"
    if ambient == "unsat" or (false == "unsat" and reach == "unsat") or (pre == "unsat" and feasible == "unsat"):
        return "inconsistent replay evidence"
    if feasible == "unsat":
        return "effective precondition refuted under SMT axioms"
    if false == "unsat":
        return "false postcondition admitted"
    if pre != "unsat" and feasible != "sat":
        return "no precondition witness"
    if false == "sat" or reach == "unsat":
        return "confirmed under SMT axioms"
    return "no returning countermodel"


def controls(verus, z3):
    with tempfile.TemporaryDirectory() as d:
        scratch = Path(d)
        source = scratch / "control.rs"
        source.write_text('''use vstd::prelude::*;
verus! {
fn some(x: u8) -> (r: u8) requires x == 1, ensures r == 1 { x }
fn none(x: u8) -> (r: u8) requires x == 1, x == 0, ensures r == 1 { x }
fn trivial(x: u8) -> (r: u8) requires x == 1, ensures r == r { x }
}
''')
        run = subprocess.run([str(verus), "--crate-type=lib", "--output-json", "--log=smt", source.name],
                             cwd=scratch, env={**os.environ, "VERUS_Z3_PATH": str(z3)}, text=True,
                             capture_output=True, check=True, timeout=10)
        if json.loads(run.stdout)["verus"]["commit"] != PIN:
            raise SystemExit("expected the pinned Verus release")
        hits = solve(scratch / ".verus-log/root.smt2", z3, None, 500)
    expected = {"some": (False, "confirmed under SMT axioms"), "none": (False, "effective precondition refuted under SMT axioms"),
                "trivial": (True, "confirmed under SMT axioms")}
    got = {name.rsplit("::", 1)[-1]: (trivial, verdict(row)) for name, (_, trivial, row, _) in hits.items()}
    if got != expected:
        raise SystemExit(f"vacuity controls: {got}")
    print("controls distinguish a witness, contradictory requires and a reflexive postcondition", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--z3", type=Path, required=True)
    parser.add_argument("--arch", choices=("aarch64", "x86_64"))
    parser.add_argument("--query-ms", type=int, default=500)
    parser.add_argument("--check", type=Path, metavar="VERUS", help="test with a small pinned-Verus fixture")
    parser.add_argument("--capture", type=Path, metavar="VERUS", help="capture default native Linux logs before auditing")
    parser.add_argument("--only-export", action="append", default=[], metavar="NAME", help="select an export from the target ledger")
    parser.add_argument("logs", nargs="*", help="UNIT=DIR; without --arch, audit all labeled bodies in these logs")
    args = parser.parse_args()
    if args.check:
        controls(args.check.resolve(), args.z3.resolve())
    if not args.logs:
        return not args.check
    if not 1 <= args.query_ms <= 10_000:
        parser.error("expected 1–10000 ms per query")
    start = time.monotonic()
    manifest = exports(args.arch) if args.arch else None
    if args.only_export:
        if manifest is None:
            parser.error("--only-export requires --arch")
        wanted = set(args.only_export)
        if not wanted <= set().union(*manifest.values()):
            parser.error("requested export not in the target ledger")
        manifest = {u: {k: v for k, v in rows.items() if k in wanted} for u, rows in manifest.items()}
    matches = defaultdict(lambda: defaultdict(list))
    supplied = {}
    for arg in args.logs:
        unit, sep, root = arg.partition("=")
        if not sep or not unit or not root or unit in supplied:
            parser.error(f"expected unique UNIT=DIR: {arg}")
        supplied[unit] = root
    if args.capture:
        capture(args.capture.resolve(), args.z3.resolve(), supplied, args.arch)
    for unit, root in supplied.items():
        if manifest is not None:
            baseline = Path(root) / "baseline.json"
            if not baseline.is_file():
                parser.error(f"no production capture receipt for {unit}")
            report = json.loads(baseline.read_text())
            if (report["verus"]["commit"] != PIN or report["verus"]["platform"] != {"os": "linux", "arch": args.arch}
                    or not report["verification-results"]["success"]
                    or not report["verification-results"]["is-verifying-entire-crate"]):
                parser.error(f"not a verified default Linux capture for {unit}")
        files = sorted(Path(root).glob("*.smt2"))
        if not files:
            parser.error(f"no SMT logs for {unit}")
        names = set().union(*manifest.get(unit, {}).values()) if manifest is not None else None
        for path in files:
            try:
                solved = solve(path, args.z3.resolve(), names, args.query_ms)
            except (ValueError, subprocess.TimeoutExpired) as e:
                print(f"could not replay {unit}/{path.name}: {e}", file=sys.stderr)
                continue
            for name, (location, trivial, values, reasons) in solved.items():
                short = name.rsplit("::", 1)[-1]
                if manifest is None or exported_here(short, location):
                    matches[unit][short].append((name, trivial, values, reasons))
    if manifest is None:
        manifest = {u: {n: {n} for n in hits} for u, hits in matches.items()}
    print("unit\tentry\tbody\tbaseline,pre,false,reach,post-alone,feasible,ambient\tverdict\tobvious tautology"
          "\tpost follows from pre\tpre-existence unknown reason\tpre-feasibility unknown reason")
    counts = Counter()
    for unit, entries in sorted(manifest.items()):
        for name, candidates in sorted(entries.items()):
            bodies = [body for n in candidates for body in matches[unit][n]]
            if len(bodies) == 1:
                body, trivial, values, reasons = bodies[0]
                state = verdict(values)
            else:
                body, trivial, values = "-", "-", []
                state = "multiple possible bodies" if bodies else "no unambiguous explicit return obligation"
                if unit not in supplied:
                    state = "unit not captured"
            counts[state] += 1
            implied = values[4] == "unsat" if state == "confirmed under SMT axioms" else "-"
            why = [reasons[i] if values[i] == "unknown" else "-" for i in (1, 5)] if values else ["-", "-"]
            print(unit, name, body, ",".join(values) or "-", state, trivial, implied, *why, sep="\t")
    print(f"{sum(counts.values())} entries in {time.monotonic()-start:.2f}s: {dict(counts)}", file=sys.stderr)
    return not counts or set(counts) != {"confirmed under SMT axioms"}


if __name__ == "__main__":
    raise SystemExit(main())
