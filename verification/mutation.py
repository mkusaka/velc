#!/usr/bin/env python3
"""Make wrong versions of the source by rule, and see who notices each of them.

usage: mutation.py run --verus DIR --work DIR [--objects DIR --sdk DIR --musl DIR] [UNIT ...]
       mutation.py test --verus DIR --work DIR
       mutation.py relink --verus DIR --work DIR --objects DIR --sdk DIR --musl DIR
       mutation.py active --verus DIR --work DIR --out FILE
       mutation.py report --work DIR [--write]

`mutation/` finds the places. A mutant changes one of them, in code or in a
contract, and ends in one of these classes:

a refused     Verus reports a failed proof in the changed function, or for a
              contract in a function that uses it
b found       a test of the unit fails with it (mutation-tests.tsv)
c survived    Verus accepts it or never sees it, and the tests of the unit pass
d equal       the same object code, or listed with a reason in mutation-equal.tsv
e undecided   it does not compile, or no test failed and the solver gave up, or
              it was accepted and there is no test to run

The order is by cost: compile and compare the object, prove, test. Verus proves
each function from the contracts of the others, so a wrong body can only fail in its
own function. One run therefore judges one wrong body in every function of a unit, if
each error is in one changed function and no other. A weaker `requires` can only fail
in its own function too, but one of another function in the same run can hide that,
so it is judged once more alone if it was accepted. A weaker `ensures` is always
judged alone: it can fail wherever its function is called, which the text does not
always show, since a macro or an operator calls too, and a second one can take away
the very proof that would fail. `test` has an example of each.

What Verus never sees is not proven here either: a weaker `requires` of a trusted
body can only be noticed by a property test, and a weaker `ensures` that no
proven function uses likewise. The report counts both apart.

A crate that units import (crates.tsv, `built`) is one of the UNITs, by its name: velc-base. Its own object has
almost nothing, since most of it is inlined. So the objects of a mutant are that of the crate and those of every unit
that can use it, all compiled again, and its tests run against a library with all of these units.
A contract that the crate can do without is tried in the proofs of the crates and units above it.

This needs native Linux of the architecture; the code of the other one is left out.
The tests need AArch64. A verdict of one architecture is enough for common code, so
x86-64 takes the list of `active` there and only looks at what is not in it.
Results are kept in WORK, one file for each unit, and a second run goes on there.
"""
import argparse
import collections
import concurrent.futures as futures
import hashlib
import json
import os
import pathlib
import pickle
import platform
import queue
import re
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
HERE = ROOT / "verification"
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "tools/aarch64"), str(ROOT / "tools"), str(HERE)]
import build  # noqa: E402
import crates  # noqa: E402

TABLE = ROOT / "docs/porting/checks/mutation.tsv"
EQUAL = HERE / "mutation-equal.tsv"
TESTS = HERE / "mutation-tests.tsv"
# The tests of a unit that has no row there but a directory of its name.
PROGRAMS = "python3 tests/aarch64/project/run.py --musl {{musl}} --velc {{sdk}} --jobs 2 --timeout 10 tests/{}/"
CLASSES = {"refused": "a", "found": "b", "survived": "c", "equal": "d", "undecided": "e"}
FLAGS = [f for f in build.FLAGS if not f.startswith(("-Dwarnings", "--error-format"))] + ["--cap-lints=allow"]
if platform.machine() == "x86_64":
    FLAGS = [f for f in FLAGS if "outline-atomics" not in f]
# Z3 may prefix a Verus diagnostic when the two write to the same stream.
VERUS_ERROR = re.compile(r"^(?:WARNING: )?error(?:\[E\d+\])?: (.*)", re.M)
# What Verus says about a proof; everything else is a fault of the mutant.
FAILED = re.compile(r"(?:pre|post)condition not satisfied|invariant not satisfied|assertion failed|possible (?:arithmetic|division|bit|truncat)|"
                    r"unable to prove|could not prove termination|decreases not satisfied|requires not satisfied|assertion not satisfied|"
                    r"`bit_vector` assertion|value may fail to meet|cannot show (?:invariant|atomic precondition) holds|not satisfied|"
                    r"recommendation not met|might not be allowed|index out of bounds|unreachable|may be out of|failed")
GAVE_UP = re.compile(r"[Rr]esource limit|rlimit|timed? ?out")
# Ghost ownership: used twice, or lent and used.
OWNED = {"E0382", "E0499", "E0502", "E0503", "E0505", "E0506", "E0507", "E0277", "E0381"}


def units():
    """Name of a unit or crate to its item of build.py."""
    out = {u[0]: u for u in build.units(None)}
    out.update({c: (c, f"crates/{c}/src/lib.rs", c.replace("-", "_"), "2024") for c in crates.graph(ROOT)})
    if platform.machine() == "x86_64":
        del out["quad"]
        for crate, unit in build.components.STATIC.items():
            out.setdefault(unit, (unit, f"crates/velc-{crate}/src/standalone.rs", f"velc_{crate}", "2024"))
    return out


def sources(item):
    """The files whose home is this unit. A shared file belongs to one crate."""
    root = ROOT / item[1]
    if item[0] in crates.graph(ROOT):
        return sorted(root.parent.rglob("*.rs"))
    if item[0] != "core":
        return sorted(root.parent.glob("*.rs"))
    paths = re.findall(r'#\[path = "([^"]+)"\]', root.read_text())
    folders = {(root.parent / p).resolve().parent for p in paths} | {root.parent}
    return sorted(f for c in folders for f in c.glob("*.rs"))


def users(crate, built):
    """The units that can use a crate, as (item, text): a file in their folders, or in a folder that they include,
    names it or a crate that rests on it, or the unit still includes files of its own folder. No mutant is in another
    folder that the crate shares with units."""
    graph, own = built.uses, {crate} & set(built.shared[crate])
    names = "|".join(built.name(c) for c in graph if c == crate or crate in built.below(c))
    found = []
    for item in units().values():
        todo, seen, text = [pathlib.Path(item[1]).parts[1]], set(), ""
        while todo and item[0] not in graph:
            if (folder := todo.pop()) not in seen:
                seen.add(folder)
                here = "".join(f.read_text() for f in (ROOT / "crates" / folder).rglob("*.rs"))
                todo += re.findall(r'"\.\./\.\./(velc-\w+)/', here)
                text += here
        if own & seen or re.search(rf"\b(?:{names})::", text):
            found.append((item, text))
    return found


class Function:
    def __init__(self, row, text):
        self.file, self.path, self.name = row["file"], row["fn"], row["name"]
        self.start, self.end = row["span"]
        self.body, self.verus, self.mode = row["body"], row["verus"], row["mode"]
        self.trusted, self.exported, self.words = row["trusted"], row["exported"], set(row["words"])
        self.text = text[self.start:self.end]
        self.mutants = []
        self.key = f"{self.file}:{self.path}"

    @property
    def proven(self):
        return self.verus and self.mode == "exec" and not self.trusted


class Mutant:
    def __init__(self, function, row, text):
        self.function = function
        self.start, self.end = row["at"]
        self.line, self.kind, self.op, self.to = row["line"], row["kind"], row["op"], row["to"]
        self.was = text[self.start:self.end].decode()

    def finish(self, seen):
        """A name without a line number, so that it stays when lines move."""
        name = f"{self.function.key}\t{self.kind} {self.op}\t" + " ".join(f"{self.was} -> {self.to}".split())
        seen[name] += 1
        self.id = f"{name}\t{seen[name]}"
        self.rank = hashlib.sha256(self.id.encode()).hexdigest()
        # The verdict stands as long as the function and its place stay.
        self.digest = hashlib.sha256(self.function.text + self.id.encode()).hexdigest()[:16]


def points(files, base=ROOT):
    target = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target/mutation"))
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")}
    subprocess.run(["cargo", "build", "--quiet", "--locked", "--manifest-path", str(HERE / "mutation/Cargo.toml")],
                   check=True, cwd=ROOT, env={**env, "CARGO_TARGET_DIR": str(target)})
    names = [str(f.relative_to(base)) for f in files]
    out = subprocess.run([target / "debug/velc-mutation-points", *names], cwd=base, check=True, text=True, capture_output=True).stdout
    texts = {n: (base / n).read_bytes() for n in names}
    functions, seen = [], collections.Counter()
    for line in out.splitlines():
        row = json.loads(line)
        if "fn" in row:
            functions.append(Function(row, texts[row["file"]]))
        else:
            m = Mutant(functions[-1], row, texts[functions[-1].file])
            m.finish(seen)
            functions[-1].mutants.append(m)
    return functions


class Tree:
    """A copy of the crates that one job at a time changes."""

    def __init__(self, base):
        base.mkdir(parents=True, exist_ok=True)
        self.root = pathlib.Path(tempfile.mkdtemp(dir=base, prefix="tree-"))
        # rustup resolves the compiler from the working directory, not the source file.
        shutil.copy(ROOT / "rust-toolchain.toml", self.root)
        # Copies, since a program finds its tree from its own place.
        skip = shutil.ignore_patterns("__pycache__", "target")
        for part in ("crates", "verification", "tools", "tests/contracts", "docs/porting/structure"):
            if (ROOT / part).exists():
                shutil.copytree(ROOT / part, self.root / part, ignore=skip)
        self.changed = set()

    def put(self, edits):
        """Replace (file, start, end, text). Returns how each file moved."""
        self.reset()
        moved = collections.defaultdict(list)
        for file, start, end, new in edits:
            moved[file].append((start, end, new.encode()))
        for file, list_ in moved.items():
            text = (ROOT / file).read_bytes()
            for start, end, new in sorted(list_, reverse=True):
                text = text[:start] + new + text[end:]
            (self.root / file).write_bytes(text)
            self.changed.add(file)
        return moved

    def reset(self):
        for file in self.changed:
            shutil.copyfile(ROOT / file, self.root / file)
        self.changed.clear()


def shifted(offset, edits, end):
    """Where an offset of the original file is after the edits."""
    return offset + sum(len(new) - (b - a) for a, b, new in edits if b <= offset and (end or a < offset))


class Unit:
    def __init__(self, name, args):
        self.name, self.args = name, args
        self.item = units()[name]
        self.functions = points(sources(self.item))
        self.work = args.work / name
        self.work.mkdir(parents=True, exist_ok=True)
        self.store = args.work / f"{name}.jsonl"
        self.old = {}
        if self.store.exists():
            for line in self.store.read_text().splitlines():
                row = json.loads(line)
                self.old[row["id"], row["digest"]] = row
        self.lock = threading.Lock()
        self.trees = queue.Queue()
        for _ in range(args.jobs):
            self.trees.put(Tree(self.work))
        self.spent = collections.Counter()
        self.since, self.until = time.monotonic(), None

    def close(self):
        shutil.rmtree(self.work, ignore_errors=True)

    def imports(self, chain):
        return self.args.crates.imports(chain)

    def compile(self, tree):
        return self.compile_unit(tree, self.item, self.imports("rustc"))

    def objects(self, blob):
        """What compile() gave, as {unit: object}."""
        return {self.name: blob}

    def compile_unit(self, tree, item, imports):
        out = tree.root / "out.o"
        out.unlink(missing_ok=True)
        _, source, crate, edition = item
        run = subprocess.run(
            ["rustc", "--crate-name", crate, "--edition", edition, *FLAGS, "--extern", f"vstd={self.args.verus}/libvstd.rlib",
             "-L", f"dependency={self.args.verus}", *imports, "--emit=obj", "-o", str(out), source],
            cwd=tree.root, text=True, capture_output=True, env={**os.environ, "RUSTC_BOOTSTRAP": "0"})
        return (out.read_bytes() if run.returncode == 0 else None), run.stderr

    def active(self):
        """The functions that this target compiles, asked with an error in each of them."""
        tree = self.trees.get()
        try:
            found = [f for f in self.functions if f.mode == "exec" and f.body is not None]
            tree.put([(f.file, f.body, f.body, f'compile_error!("active {i}");') for i, f in enumerate(found)])
            made, errors = self.compile(tree)
            tree.reset()
            hit = {int(n) for n in re.findall(r"^error: active (\d+)$", errors, re.M)}
        finally:
            self.trees.put(tree)
        if not hit and made is None:
            raise SystemExit(f"{self.name}: no function is compiled: {errors[:500]}")
        return {found[i].key for i in hit}

    def verus(self, tree, edits):
        """Errors of a run as (message, code, functions at its places), or None if nothing was proven."""
        moved = tree.put(edits)
        _, source, crate, edition = self.item
        started = time.monotonic()
        run = subprocess.run(
            [f"{self.args.verus}/verus", "--output-json", "--error-format=json", "--crate-name", crate, "--edition", edition,
             *FLAGS, *self.imports("verus"), "--num-threads", "2", source],
            cwd=tree.root, text=True, capture_output=True,
            env={**os.environ, "VERUS_Z3_PATH": os.environ.get("VERUS_Z3_PATH", f"{self.args.verus}/z3")})
        self.spent["prove"] += time.monotonic() - started
        self.spent["runs"] += 1
        tree.reset()
        places = collections.defaultdict(list)
        for f in self.functions:
            edits_ = moved.get(f.file, [])
            places[f.file].append((shifted(f.start, edits_, False), shifted(f.end, edits_, True), f.key))
        errors = []
        for line in run.stderr.splitlines():
            if not line.startswith("{"):
                continue
            d = json.loads(line)
            if d.get("level") != "error" or d["message"].startswith("aborting due to"):
                continue
            hit = set()
            for s in d["spans"]:
                # A failed precondition also shows the contract of the callee.
                if s["label"] and "failed precondition" in s["label"] and len(d["spans"]) > 1:
                    continue
                name = os.path.relpath(tree.root / s["file_name"], tree.root)
                hit |= {k for a, b, k in places.get(name, []) if a <= s["byte_start"] < b}
            errors.append((d["message"], (d.get("code") or {}).get("code"), hit))
        try:
            result = json.loads(run.stdout[run.stdout.index("{"):])["verification-results"]
            # In a small crate every proof may have failed.
            done = result.get("verified", 0) + result.get("errors", 0) > 0 and not result.get("encountered-vir-error")
        except (ValueError, KeyError):
            done = False
        if not done and not errors:
            errors.append((run.stderr[-300:], None, set()))
        return done, errors

    # -- the stages

    def choose(self):
        a = self.args
        active = self.active() - a.known
        proven = {f.name for f in self.functions if f.proven and f.key in active}
        equal = argued()
        groups = {0: [], 1: [], 2: []}
        for f in self.functions:
            if f.mode != "exec" or f.body is not None and f.key not in active or a.functions and f.key not in a.functions:
                continue
            near = not f.proven and bool(proven & (f.words - {f.name}))
            f.group = 0 if f.proven else 1 if near else 2
            f.queue = []
            for m in f.mutants:
                m.unit, m.verdict, m.note = self.name, None, ""
                if m.kind.split()[0] not in a.kinds:
                    continue
                if (m.id, m.digest) in equal:
                    m.verdict, m.note = "equal", "reading: " + equal[m.id, m.digest]
                f.queue.append(m)
            # Rules in turn, since most mutants change a constant.
            order = collections.defaultdict(list)
            for m in sorted(f.queue, key=lambda m: m.rank):
                order[m.op.rstrip("+-1") if m.op.startswith("const") else m.op].append(m)
            f.queue = [m for _, _, m in sorted((n, m.rank, m) for l in order.values() for n, m in enumerate(l))]
            groups[f.group].append(f)
        chosen, left = [], 0
        for g in groups:
            if g > a.reach:
                continue
            here = sorted(groups[g], key=lambda f: hashlib.sha256(f.key.encode()).hexdigest())
            for n in range(max((len(f.queue) for f in here), default=0)):
                for f in here:
                    if n < len(f.queue):
                        chosen.append(f.queue[n])
        if a.sample and len(chosen) > a.sample:
            chosen, left = chosen[:a.sample], len(chosen) - a.sample
        if a.part:
            first, parts = map(int, a.part.split("/"))
            chosen = chosen[first::parts]
        for m in chosen:
            row = self.old.get((m.id, m.digest))
            if row and m.verdict is None and not (row["verdict"] in a.again):
                m.verdict, m.note = row["verdict"], row["note"]
                m.kept = True
        return chosen, left

    def settle(self, m, verdict, note=""):
        m.verdict, m.note = verdict, note
        row = {"id": m.id, "digest": m.digest, "unit": self.name, "place": f"{m.function.file}:{m.function.path}", "line": m.line,
               "kind": m.kind, "op": m.op, "was": m.was, "to": m.to, "verdict": verdict, "note": note,
               "proven": m.function.proven, "trusted": m.function.trusted, "arch": platform.machine()}
        with self.lock, self.store.open("a") as out:
            out.write(json.dumps(row) + "\n")

    def late(self, part=1.0):
        """Whether this part of the time of the unit is over, so that each stage gets some."""
        return self.until is not None and time.monotonic() > self.since + part * (self.until - self.since)

    def compare(self, mutants):
        """Compile each and drop those with the object of the original."""
        tree = self.trees.get()
        self.original, errors = self.compile(tree)
        self.trees.put(tree)
        if self.original is None:
            raise SystemExit(f"{self.name} does not compile: {errors[:800]}")

        def one(m):
            if self.late(0.3):
                return
            tree = self.trees.get()
            try:
                tree.put([(m.function.file, m.start, m.end, m.to)])
                blob, errors = self.compile(tree)
                tree.reset()
            finally:
                self.trees.put(tree)
            if blob is None:
                first = match[0] if (match := VERUS_ERROR.search(errors)) else "?"
                self.settle(m, "undecided", "compile: " + first[:160])
            elif blob == self.original:
                self.settle(m, "equal", "object")
            else:
                m.object = hashlib.sha256(blob).hexdigest()

        started = time.monotonic()
        with futures.ThreadPoolExecutor(self.args.jobs) as pool:
            list(pool.map(one, mutants))
        self.spent["compile"] += time.monotonic() - started

    def round(self, group):
        """One run of Verus for mutants of one kind, and more where it does not decide.

        No verdict comes from an error that another mutant of the run could have caused, nor from
        the silence of a proof that another one could have made easier.
        What stays without a verdict was accepted."""
        group, accepted = list(group), []
        while group:
            tried, tree = group, self.trees.get()
            try:
                done, errors = self.verus(tree, [(m.function.file, m.start, m.end, m.to) for m in group])
            finally:
                self.trees.put(tree)
            hit, unclear = collections.defaultdict(list), False
            for message, code, where in errors:
                owners = group if len(group) == 1 else [m for m in group if m.function.key in where]
                if len(owners) == 1:
                    hit[owners[0]].append((message, code))
                else:
                    unclear = True
            for m, said in hit.items():
                refused = [t for t, _ in said if FAILED.search(t) and not GAVE_UP.search(t)]
                owned = [t for t, code in said if code in OWNED and code != "E0277"]
                if done and refused:
                    place = "" if m.kind == "exec" else " in " + ", ".join(sorted(
                        {k.rsplit(":", 1)[-1] for _, _, w in errors for k in w if len(group) == 1 or k == m.function.key})[:3])
                    self.settle(m, "refused", refused[0][:80] + place)
                elif done:
                    m.gave_up = said[0][0][:100]
                    accepted.append(m)
                elif owned:
                    self.settle(m, "refused", "ownership: " + owned[0][:80])
                else:
                    self.settle(m, "undecided", "verus: " + said[0][0][:160])
            group = [m for m in tried if m not in hit]
            if done and not unclear and (len(tried) == 1 or tried[0].kind == "exec"):
                return accepted + group
            if done:
                return accepted + [m for each in group if not self.late(0.75) for m in self.round([each])]
            # Nothing was proven: some mutant is refused before that.
            if not hit:
                half = len(group) // 2
                return accepted + self.round(group[:half]) + self.round(group[half:])
        return accepted

    def prove(self, mutants):
        """Verus on every mutant that it can judge. Returns those that it accepts."""
        out = [m for m in mutants if m.kind == "exec" and not m.function.proven]
        rounds = []
        for kind in ("exec", "requires", "ensures"):
            waiting = []
            for m in mutants:
                if m.kind != kind or kind == "exec" and not m.function.proven:
                    continue
                if kind == "requires" and m.function.trusted:
                    m.note = "the caller's promise to a trusted body"
                    out.append(m)
                    continue
                waiting.append(m)
            if kind == "ensures":
                rounds += [[m] for m in waiting]
                continue
            while waiting:
                busy, group, rest = set(), [], []
                for m in waiting:
                    (rest if m.function.key in busy else group).append(m)
                    busy.add(m.function.key)
                rounds.append(group)
                waiting = rest
        if rounds:
            tree = self.trees.get()
            done, errors = self.verus(tree, [])
            self.trees.put(tree)
            if not done or errors:
                raise SystemExit(f"{self.name} is not proven without a change: {errors[:3]}")

        def one(group):
            if self.late(0.75):
                return []
            took = time.monotonic()
            accepted = self.round(group)
            print(f"  {self.name}: {len(group)} {group[0].kind} in one run, {time.monotonic() - took:.0f} s", flush=True)
            return accepted

        with futures.ThreadPoolExecutor(max(1, self.args.jobs // 2)) as pool:
            for accepted in pool.map(one, rounds):
                out += accepted
        for m in mutants:
            if m.kind == "requires" and not m.note:
                m.note = "the proof does not need it"
            elif m.kind == "ensures" and not m.note:
                m.note = "no proof needs it"
        return out

    def test(self, mutants):
        commands = tests(self.name)
        wanted = any(m.kind == "exec" and m.verdict is None for m in mutants) and any(k == "test" for k, _ in commands)
        bench = Bench(self, commands) if wanted and self.args.sdk and not self.late() else None
        seen = {}
        started = time.monotonic()
        for m in mutants:
            if m.verdict or self.late():
                continue
            gave_up = getattr(m, "gave_up", "")
            if m.kind == "exec":
                if bench is None or not bench.commands:
                    failed, ran = None, 0
                elif m.object in seen:
                    failed, ran = seen[m.object], 1
                else:
                    tree = self.trees.get()
                    tree.put([(m.function.file, m.start, m.end, m.to)])
                    blob, _ = self.compile(tree)
                    tree.reset()
                    self.trees.put(tree)
                    failed, ran = bench.run(blob, m), 1
                    seen[m.object] = failed
            else:
                failed, ran = self.contract(m, commands)
            if failed:
                self.settle(m, "found", failed)
            elif gave_up:
                self.settle(m, "undecided", "verus: " + gave_up)
            elif m.kind == "exec" and not ran:
                self.settle(m, "undecided", "no test ran" + ("; the proof accepts it" if m.function.proven else ""))
            else:
                self.settle(m, "survived", m.note)
        self.spent["test"] += time.monotonic() - started

    def contract(self, m, commands):
        """The property tests get the tree with the changed contract."""
        own = [c for k, c in commands if k == "contract"]
        if not own:
            return None, 0
        tree = self.trees.get()
        try:
            tree.put([(m.function.file, m.start, m.end, m.to)])
            for c in own:
                c = c.format(tree=tree.root, function=m.function.path, file=m.function.file, verus=self.args.verus, unit=self.name)
                if quiet(c, 120)[0]:
                    return c[:80], 1
        finally:
            tree.reset()
            self.trees.put(tree)
        return None, 1


class Crate(Unit):
    """A crate that units import."""

    def __init__(self, name, args):
        super().__init__(name, args)
        self.users = users(name, args.crates)

    def imports(self, chain):
        return self.args.crates.imports(chain, self.name)

    def compile(self, tree):
        below = crates.of(tree.root, tree.root / "with-crates", self.args.verus, more=["--cap-lints=allow"])
        made = {}
        for crate in below.uses:
            if wrong := below.compile(crate, lint=False):
                return None, wrong
            # Inlined code may only be emitted in a caller, including the C entry.
            if crate == self.name or self.name in below.below(crate):
                made[below.name(crate)] = below.outputs(crate, "rustc")[0].read_bytes()
        imports = below.imports("rustc")
        for item, _ in self.users:
            made[item[0]], wrong = self.compile_unit(tree, item, imports)
            if wrong and made[item[0]] is None:
                return None, wrong
        return pickle.dumps(sorted(made.items())), ""

    def objects(self, blob):
        return dict(pickle.loads(blob))

    def prove(self, mutants):
        """What the crate accepts is judged by the proofs above it, if it is a contract."""
        def one(m):
            if m.kind == "exec" or self.late(0.75):
                return
            tree = self.trees.get()
            try:
                tree.put([(m.function.file, m.start, m.end, m.to)])
                asked, refused, broken = self.above(tree, m.function.name)
            finally:
                tree.reset()
                self.trees.put(tree)
            if refused:
                self.settle(m, "refused", refused)
            elif broken:
                self.settle(m, "undecided", broken)
            elif asked:
                m.note = f"no proof of the crate or of {asked} above it needs it"

        accepted = super().prove(mutants)
        with futures.ThreadPoolExecutor(max(1, self.args.jobs // 2)) as pool:
            list(pool.map(one, accepted))
        return [m for m in accepted if m.verdict is None]

    def above(self, tree, function):
        """Prove the crates above and the units that name the function. How many were asked, which proof refused it,
        and what went wrong otherwise."""
        def judge(name, log):
            said = VERUS_ERROR.findall(log) or [log[-100:]]
            proof = [t for t in said if FAILED.search(t) and not GAVE_UP.search(t)]
            return (asked, f"{proof[0][:80]} in {name}", None) if proof else (asked, None, f"verus: {said[0][:120]} in {name}")

        callers = [item for item, text in self.users if re.search(rf"\b{function}\b", text)]
        below, asked = crates.of(tree.root, tree.root / "with-crates", self.args.verus, more=["--cap-lints=allow"]), 0
        for crate in below.uses:
            _, wrong = below.verify(crate)
            if wrong:
                # A crate that is not proved gives nothing to those above it.
                return judge(crate, wrong)
            asked += self.name in below.below(crate)
        for name, source, crate, edition in callers:
            run = subprocess.run(
                [f"{self.args.verus}/verus", "--crate-name", crate, "--edition", edition, *FLAGS, *below.imports("verus"), "--num-threads", "2", source],
                cwd=tree.root, text=True, capture_output=True,
                env={**os.environ, "VERUS_Z3_PATH": os.environ.get("VERUS_Z3_PATH", f"{self.args.verus}/z3")})
            asked += 1
            if run.returncode:
                return judge(name, run.stderr)
        return asked, None, None


def limits():
    # A wrong allocator or loop must not take the machine.
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    # gaps/formats.c writes files of 2 GiB, the longest output that printf can count,
    # and vector/smoke.c a few bytes behind the first 4 GiB.
    resource.setrlimit(resource.RLIMIT_FSIZE, (5 << 30, 5 << 30))


def quiet(command, limit, tail=600):
    """Exit status, or `timeout`, and the end of the output."""
    with tempfile.TemporaryFile() as out:
        run = subprocess.Popen(["bash", "-c", command], cwd=ROOT, stdin=subprocess.DEVNULL, stdout=out, stderr=out,
                               start_new_session=True, preexec_fn=limits)
        try:
            code = run.wait(limit)
        except subprocess.TimeoutExpired:
            code = "timeout"
        try:
            os.killpg(run.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        run.wait()
        out.seek(max(0, out.seek(0, 2) - tail))
        return code, out.read().decode(errors="replace")


class Bench:
    """The tests of a unit against the C library with its affected objects replaced."""

    def __init__(self, unit, commands):
        import sdk
        import split_unit
        self.unit, self.split = unit, split_unit.split
        self.objects = unit.args.objects
        present = [u for u in sdk.units() if (self.objects / f"{u}.o").exists()]
        self.hooks = split_unit.replaced((self.objects / f"{u}.o").read_bytes() for u in present)
        self.prefix = unit.work / "sdk"
        shutil.rmtree(self.prefix, ignore_errors=True)
        shutil.copytree(unit.args.sdk, self.prefix, symlinks=True)
        self.shared = None
        # A test may start programs that load libc.so, and nothing in its command says so.
        if any("{velc}" in c or "{sdk}" in c for k, c in commands if k == "test"):
            every = unit.work / "objects"
            shutil.rmtree(every, ignore_errors=True)
            every.mkdir()
            for u in [*present, sdk.LINKER]:
                (every / f"{u}.o").symlink_to((self.objects / f"{u}.o").resolve())
            self.shared = lambda: sdk.shared(argparse.Namespace(objects=every), self.prefix / "lib/libc.so", [*present, sdk.LINKER])
            self.every = every
        self.out = unit.work / "out"
        fill = dict(musl=unit.args.musl, sdk=self.prefix, velc=self.prefix / "lib", out=self.out, refs=unit.args.musl.parent)
        fill["tree"] = "{tree}"
        self.commands = [c.format(**fill, verus=unit.args.verus, unit=unit.name) for k, c in commands if k == "test"]
        self.names = {c: " ".join(raw.replace("python3 ", "").replace("tests/aarch64/", "").split(" --musl")[0].split()[:1]
                                  + [w for w in re.sub(r"--\S+ \S+", "", raw.partition(" --musl")[2]).split()[1:]])[:80]
                      for c, raw in zip(self.commands, [c for k, c in commands if k == "test"])}
        self.limit, self.installed = {}, {}
        self.install(unit.original)
        for c in list(self.commands):
            started = time.monotonic()
            code, text = self.quiet(c, 300)
            took = time.monotonic() - started
            print(f"  {unit.name}: {took:.1f} s for {self.names[c]}", flush=True)
            if code or re.search(r"^0 programs", text, re.M):
                # It could not tell a wrong version from the right one.
                unit.args.problems.append(f"{unit.name}: a test fails or compares nothing without a change: {self.names[c]}")
                print(text)
                self.commands.remove(c)
            self.limit[c] = 20 + 6 * took

    def quiet(self, command, limit, m=None):
        shutil.rmtree(self.out, ignore_errors=True)
        self.out.mkdir()
        if "{tree}" not in command:
            return quiet(command, limit)
        tree = self.unit.trees.get()
        try:
            tree.put([(m.function.file, m.start, m.end, m.to)] if m else [])
            return quiet(command.replace("{tree}", str(tree.root)), limit)
        finally:
            tree.reset()
            self.unit.trees.put(tree)

    def install(self, blob):
        new = {name: data for name, data in self.unit.objects(blob).items() if self.installed.get(name) != data}
        # A failed shared link or archive update can leave any changed object behind.
        for name in new:
            self.installed.pop(name, None)
        if self.shared:
            for name, data in new.items():
                (self.every / f"{name}.o").unlink()
                (self.every / f"{name}.o").write_bytes(data)
            self.shared()
        for name, data in new.items():
            if name != "ldso":
                self.replace(name, data)
            self.installed[name] = data

    def replace(self, name, blob):
        members = self.unit.work / "members"
        shutil.rmtree(members, ignore_errors=True)
        members.mkdir()
        for member, data in self.split(name, blob, self.hooks).items():
            (members / member).write_bytes(data)
        # A mutant may have other sections, and so other members.
        archive = self.prefix / "lib/libc.a"
        listed = subprocess.run(["ar", "t", archive], check=True, text=True, capture_output=True).stdout.split()
        subprocess.run(["ar", "dD", archive, *(m for m in listed if m.removesuffix(".o").split("-")[0] == name)], check=True)
        subprocess.run(["ar", "rcsD", archive, *sorted(members.iterdir())], check=True)

    def run(self, blob, m):
        """The first test that fails twice, or None."""
        try:
            self.install(blob)
        except (subprocess.CalledProcessError, SystemExit, ValueError) as e:
            # split() refuses an object, for instance if nothing would load a hook. The build of the library
            # stops there too. The unchanged object went through install() before, outside of this handler.
            return f"linking: {e}"[:80]
        for c in self.commands:
            code = self.quiet(c, self.limit[c], m)[0]
            if code and self.quiet(c, self.limit[c], m)[0]:
                return self.names[c] + (" timeout" if code == "timeout" else "")
        return None


def rows(path, width):
    for line in path.read_text().splitlines():
        if line and not line.startswith("#"):
            cells = line.split("\t")
            if len(cells) != width:
                raise SystemExit(f"{path.name}: {len(cells)} columns instead of {width}: {line}")
            yield cells


def tests(unit):
    own = [(kind, command) for name, kind, command in rows(TESTS, 3) if name == unit]
    if not any(kind == "test" for kind, _ in own) and any((ROOT / "tests" / unit).glob("*.c")):
        own.append(("test", PROGRAMS.format(unit)))
    return own


def argued():
    """Identity and digest of a mutant to the reason why it does the same.

    The digest is over the function, so a change there asks for a new reading."""
    return {("\t".join(cells[:4]), cells[4]): cells[5] for cells in rows(EQUAL, 6)}


def changed(revision):
    """Unit to the functions whose text is not in the revision."""
    diff = subprocess.run(["git", "diff", "--name-only", "--diff-filter=d", revision, "--", "crates/*.rs"],
                          cwd=ROOT, check=True, text=True, capture_output=True).stdout.split()
    out = {}
    with tempfile.TemporaryDirectory() as old:
        old = pathlib.Path(old)
        for f in diff:
            run = subprocess.run(["git", "show", f"{revision}:{f}"], cwd=ROOT, capture_output=True)
            if run.returncode == 0:
                (old / f).parent.mkdir(parents=True, exist_ok=True)
                (old / f).write_bytes(run.stdout)
        before = {}
        if there := sorted(old.rglob("*.rs")):
            before = {(f.key, f.text) for f in points(there, old)}
        for name, item in units().items():
            mine = [f for f in sources(item) if str(f.relative_to(ROOT)) in diff]
            new = {f.key for f in points(mine) if (f.key, f.text) not in before} if mine else ()
            if new:
                out[name] = new
    return out


def active(args):
    """Write the functions that this architecture compiles."""
    args.jobs = 1
    with args.out.open("w") as out:
        for name in units():
            unit = (Crate if name in args.crates.uses else Unit)(name, args)
            try:
                out.writelines(f"{key}\n" for key in sorted(unit.active()))
            except SystemExit as e:
                print(e)
            unit.close()
    return 0


def asked(names):
    """The units with these names, or all. `group K/N` is not a name."""
    if names and names[0] != "group" and (unknown := sorted(set(names) - set(units()))):
        raise SystemExit(f"no such units: {' '.join(unknown)}")
    return names or list(units())


def run(args):
    args.started, args.problems = time.monotonic(), []
    args.functions = None
    args.known = set(args.known.read_text().splitlines()) if args.known else set()
    names = asked(args.units)
    if args.units and args.units[0] == "group":
        # Units of about the same number of functions, always in the same groups.
        first, parts = map(int, args.units[1].split("/"))
        sizes = sorted(((sum(f.stat().st_size for f in sources(i)), n) for n, i in units().items()), reverse=True)
        bins = [[0, []] for _ in range(parts)]
        for size, name in sizes:
            smallest = min(bins, key=lambda b: b[0])
            smallest[0] += size
            smallest[1].append(name)
        names = bins[first][1]
        print("units:", *names)
    new = None
    if args.changed:
        new = changed(args.changed)
        print(f"changed functions: {sum(map(len, new.values()))} in {len(new)} units: {' '.join(new)}")
        names = [n for n in new if n in names]
    left = []
    for number, name in enumerate(names):
        remains = args.budget and args.budget - (time.monotonic() - args.started)
        if args.budget and remains <= 0:
            left.append(name)
            continue
        if new:
            args.functions = new[name]
        unit = (Crate if name in args.crates.uses else Unit)(name, args)
        if args.budget:
            unit.until = time.monotonic() + remains / (len(names) - number)
        try:
            if args.time:
                tree = unit.trees.get()
                unit.original, _ = unit.compile(tree)
                Bench(unit, tests(name))
                continue
            chosen, beyond = unit.choose()
            waiting = [m for m in chosen if m.verdict is None]
            print(f"{name}: {len(chosen)} mutants, {len(chosen) - len(waiting)} known, {beyond} more not chosen", flush=True)
            if waiting:
                unit.compare([m for m in waiting if m.kind == "exec"]) if any(m.kind == "exec" for m in waiting) else None
                waiting = [m for m in waiting if m.verdict is None and (m.kind != "exec" or hasattr(m, "object"))]
                print(f"{name}: {len(waiting)} differ or are contracts, {unit.spent['compile']:.0f} s", flush=True)
                accepted = unit.prove(waiting)
                print(f"{name}: {len(accepted)} not refused, {unit.spent['prove']:.0f} s in {unit.spent['runs']} runs", flush=True)
                unit.test(accepted)
                print(f"{name}: {unit.spent['test']:.0f} s of tests", flush=True)
            counts = collections.Counter((m.kind, m.verdict or "not run") for m in chosen)
            for kind in ("exec", "requires", "ensures"):
                if some := {v: n for (k, v), n in sorted(counts.items()) if k == kind}:
                    print(f"{name} {kind}: {json.dumps(some)}", flush=True)
            for m in chosen:
                if m.verdict == "survived" and not hasattr(m, "kept") and (m.kind == "exec" or args.verbose):
                    print(f"  survived {m.function.file}:{m.line} {m.function.path}: {m.was!r} -> {m.to!r} {m.note}")
            if n := sum(v for (_, k), v in counts.items() if k == "not run"):
                left.append(f"{n} mutants of {name}")
        except SystemExit as e:
            # The other units still get their verdicts, and the run fails at the end.
            args.problems.append(str(e))
        finally:
            unit.close()
    if left:
        print("out of time, not run:", ", ".join(left))
    print(f"{time.monotonic() - args.started:.0f} s")
    print(*args.problems, sep="\n")
    return bool(args.problems)


def results(work):
    """The newest verdict of every mutant that the source still has."""
    old = {}
    for store in sorted(work.rglob("*.jsonl")):
        for line in store.read_text().splitlines():
            row = json.loads(line)
            old[row["unit"], row["id"]] = row
    equal, live, out = argued(), {}, []
    for unit in sorted({u for u, _ in old}):
        live[unit] = {m.id: m for f in points(sources(units()[unit])) for m in f.mutants}
    for (unit, name), row in old.items():
        m = live[unit].get(name)
        if m is None or m.digest != row["digest"]:
            continue
        if (name, m.digest) in equal:
            row.update(verdict="equal", note="reading")
        out.append(row)
    known = {(i, m.digest) for ids in live.values() for i, m in ids.items()}
    return out, [i for i in equal if i not in known and any(i[0].startswith(f"crates/{pathlib.Path(units()[u][1]).parts[1]}/") for u in live)]


def test(args):
    """Test selection after moves and contract verdicts in mutation/test."""
    # The old units' tests must follow both the implementation and the C entry.
    moved = {
        "velc-misc": [("aarch64/project", "tests/subopt/")],
        "velc-net": [("aarch64/project", "tests/protocol/")],
        "velc-os": [("aarch64/project", "tests/rng/ tests/lcg48/")],
        "velc-math": [("math-edges", "")], "velc-text": [("aarch64/gaps", "catalogs translations")],
        "velc-thread": [("aarch64/project", "tests/sync/"), ("aarch64/upstream", "regression/pthread_rwlock-ebusy"),
                        ("aarch64/threads", "rwlock")],
        "velc-base": [("aarch64/process", ""), ("aarch64/gaps", "timers"), ("aarch64/dynamic", "timer_tls")],
        "runtime": [("contracts", "velc-base/open_named_file velc-base/own_errno_word")],
    }
    moved["velc-c"] = [pair for pairs in moved.values() for pair in pairs] + [("contracts", "velc-thread/rwlock_objects")]
    moved["execpath"] = [("contracts", "sequences/exec_no_memory")]
    moved["search"] = [("contracts", "sequences/search_refuses")]
    for name, required in moved.items():
        selected = [command.split() for kind, command in tests(name) if kind == "test" and "#" not in command]
        if missing := [(runner, names) for runner, names in required if not any(
                words[:2] == ["python3", f"tests/{runner}/run.py"] and set(names.split()) <= set(words[2:]) for words in selected)]:
            print(f"wrong: {name} lost tests: {sorted(missing)}")
            return 1
    item = ("test", "verification/mutation/test/lib.rs", "mutation_test", "2024")
    globals()["units"] = lambda: {"test": item}
    args.jobs, args.functions, args.known, args.kinds = 2, None, set(), ["ensures", "requires"]
    args.reach, args.sample, args.part, args.again, args.sdk = 0, None, None, [], None
    for names in (["other"], ["test", "other"], ["other", "test"]):
        try:
            print(f"wrong: {names} are taken as {asked(names)}")
            return 1
        except SystemExit:
            pass
    if asked([]) != ["test"] or asked(["test"]) != ["test"]:
        print("wrong: a unit is refused")
        return 1
    unit = Unit("test", args)
    try:
        chosen, _ = unit.choose()
        accepted, bad = unit.prove(chosen), 0
        for m in chosen:
            # Nobody needs what `one` gives, and nobody calls the others.
            want = "refused" if m.kind == "requires" or m.function.name in ("double", "triple") else None
            if m.verdict != want or (want is None) != (m in accepted) or getattr(m, "gave_up", ""):
                bad += 1
                print(f"wrong: {m.function.name}: {m.was!r} -> {m.to!r}: {m.verdict} {m.note}")
        print(f"{len(chosen)} contracts, {sum(m.verdict == 'refused' for m in chosen)} refused, {bad} wrong verdicts")
        return bool(bad) or {m.function.name for m in chosen} != {"one", "double", "both", "six", "outer", "triple", "nine"}
    finally:
        unit.close()


def relink(args):
    """Exercise both the shared loader and an inlined function in a static archive member."""
    args.jobs, args.problems = 1, []
    return (relink_one(args, "ldso", "load.rs", b"d.relro = survey.relro;", "", "crafted.py")
            or relink_one(args, "velc-math", "csqrt.rs", b"let mut a = z.real;", "let mut a = z.imag;", "tests/math-edges/run.py"))


def relink_one(args, name, file, line, replacement, runner):
    where = f"crates/velc-{name.removeprefix('velc-')}/src/{file}"
    text = (ROOT / where).read_bytes()
    commands = [(k, c) for k, c in tests(name) if runner in c]
    if len(commands) != 1 or text.count(line) != 1:
        print("wrong: the test or the line is not there")
        return 1
    unit = (Crate if name in args.crates.uses else Unit)(name, args)
    try:
        tree = unit.trees.get()
        unit.original, errors = unit.compile(tree)
        tree.put([(where, text.index(line), text.index(line) + len(line), replacement)])
        blob, more = unit.compile(tree)
        if not unit.original or not blob or blob == unit.original:
            print("wrong: no other object", (errors + more)[:800])
            return 1
        if name == "velc-math" and unit.objects(unit.original)["velc_c"] == unit.objects(blob)["velc_c"]:
            print("wrong: csqrt did not change velc_c")
            return 1
        if name == "velc-math":
            commands = [(k, c + " --show 0 csqrt") for k, c in commands]
        bench = Bench(unit, commands)
        right, found = bench.run(unit.original, None), bench.run(blob, None)
        print(*args.problems, f"the right {name}: {right}, the wrong one: {found}", sep="\n")
        if args.problems or right or found not in bench.names.values():
            return 1
        # A compiler or linker failure in either runner also gives a nonzero exit.
        command, = bench.commands
        code, text = quiet(command, bench.limit[command], tail=4096)
        print(text)
        diagnostic = (r"^csqrt: [1-9]\d* of \d+ blocks differ$" if name == "velc-math" else
                      r"^FAIL a late import behind RELRO: velc 1, musl [^\n]+\n +wanted 0; velc said 'protection:")
        return code != 1 or not re.search(diagnostic, text, re.M)
    finally:
        unit.close()


def report(args):
    found, stale = results(args.work)
    for name in stale:
        print("stale in mutation-equal.tsv:", *name)
    for kind in ("exec", "ensures", "requires"):
        for title, here in (("proven", lambda r: r["proven"]), ("trusted", lambda r: r["trusted"]),
                            ("other", lambda r: not r["proven"] and not r["trusted"])):
            c = collections.Counter(r["verdict"] + ("" if not r["note"].startswith("compile") else " (compile)")
                                    for r in found if r["kind"] == kind and here(r))
            if c:
                print(f"{kind:9} {title:8} {sum(c.values()):5} " + ", ".join(f"{k} {n}" for k, n in sorted(c.items())))
    places = collections.defaultdict(list)
    for r in found:
        places[r["place"], r["unit"]].append(r)
    lines = ["place\ttool\tcheck\tresult\tnote"]
    for (place, unit), here in sorted(places.items()):
        note = []
        for kind, title in (("exec", "code"), ("ensures", "ensures"), ("requires", "requires")):
            c = collections.Counter(CLASSES[r["verdict"]] for r in here if r["kind"] == kind)
            if c:
                note.append(title + " " + " ".join(f"{k}={c[k]}" for k in "abcde"))
        c = collections.Counter(r["verdict"] for r in here)
        result = "survived" if c["survived"] else "ok" if c["refused"] or c["found"] else "undecided" if c["undecided"] else "equal"
        lines.append("\t".join([place, "mutation", unit + " on " + "+".join(sorted({r["arch"] for r in here})), result, "; ".join(note)]))
    print(f"{len(lines) - 1} functions, {len(found)} mutants")
    if args.write:
        TABLE.parent.mkdir(parents=True, exist_ok=True)
        TABLE.write_text("\n".join(lines) + "\n")
    if args.rows:
        for r in found:
            if r["verdict"] == "survived" and r["kind"] == "exec":
                print(r["id"], r["digest"], "REASON", sep="\t")
    if args.list:
        for r in found:
            if r["verdict"] in args.list.split(","):
                print("\t".join([r["verdict"], r["unit"], f"{r['place']}:{r['line']}", r["kind"], r["op"], repr(r["was"]), repr(r["to"]), r["note"]]))
    return bool(stale)


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = cli.add_subparsers(dest="what", required=True)
    r = sub.add_parser("run")
    r.add_argument("--verus", type=pathlib.Path, required=True, help="directory of the verifier and libvstd.rlib")
    r.add_argument("--work", type=pathlib.Path, required=True)
    r.add_argument("--objects", type=pathlib.Path, help="made by tools/aarch64/build.py from this source")
    r.add_argument("--sdk", type=pathlib.Path, help="made from them by tools/aarch64/sdk.py; without it no test runs")
    r.add_argument("--musl", type=pathlib.Path, help="musl prefix of tools/aarch64/refs.sh")
    r.add_argument("--jobs", type=int, default=2)
    r.add_argument("--sample", type=int, help="at most so many mutants of each unit")
    r.add_argument("--part", help="K/N: every Nth of them from the Kth on")
    r.add_argument("--kinds", default="exec,ensures,requires", type=lambda s: s.split(","))
    r.add_argument("--reach", type=int, default=1, help="0 proven functions, 1 also those that use them, 2 all")
    r.add_argument("--changed", help="only functions that are not in this revision")
    r.add_argument("--budget", type=float, help="start nothing after so many seconds")
    r.add_argument("--again", default="", type=lambda s: s.split(","), help="verdicts to find again, for example survived")
    r.add_argument("--verbose", action="store_true", help="name also the contracts that nobody noticed")
    r.add_argument("--time", action="store_true", help="only run and time the tests of each unit without a change")
    r.add_argument("--known", type=pathlib.Path, help="list of `active` of the other architecture, to leave out")
    r.add_argument("units", nargs="*", help="names, or `group K/N` for one of N groups of about the same size; default all")
    r = sub.add_parser("active")
    r.add_argument("--verus", type=pathlib.Path, required=True)
    r.add_argument("--work", type=pathlib.Path, required=True)
    r.add_argument("--out", type=pathlib.Path, required=True)
    r = sub.add_parser("test")
    r.add_argument("--verus", type=pathlib.Path, required=True)
    r.add_argument("--work", type=pathlib.Path, required=True)
    r = sub.add_parser("relink")
    for name in ("--verus", "--work", "--objects", "--sdk", "--musl"):
        r.add_argument(name, type=pathlib.Path, required=True)
    r = sub.add_parser("report")
    r.add_argument("--work", type=pathlib.Path, required=True)
    r.add_argument("--write", action="store_true", help="write " + str(TABLE.relative_to(ROOT)))
    r.add_argument("--rows", action="store_true", help="survivors as rows of mutation-equal.tsv, to be read")
    r.add_argument("--list", help="verdicts to show, for example survived,undecided")
    args = cli.parse_args()
    args.work = args.work.resolve()
    args.work.mkdir(parents=True, exist_ok=True)
    if args.what == "report":
        return report(args)
    for name in ("verus", "objects", "sdk", "musl"):
        if getattr(args, name, None):
            setattr(args, name, getattr(args, name).resolve())
    args.crates = crates.made(ROOT, args.work / "crates", args.verus, plain=args.what == "active")
    if args.what == "test":
        return test(args)
    if args.what == "relink":
        return relink(args)
    return active(args) if args.what == "active" else run(args)


if __name__ == "__main__":
    sys.exit(main())
