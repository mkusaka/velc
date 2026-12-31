#!/usr/bin/env python3
"""Run the named Python litmus cases using herd7 and its upstream Arm model.

One loop-free successful exclusive pair stands for each exchange. No failed
store-exclusive attempts, mixed sizes, or OS execution are explored here.
"""
import argparse
import itertools
import pathlib
import re
import shutil
import subprocess
import tempfile

from litmus import (BUFFERED, HANDED, KNOWN, LAST_OWNER_ORDERS, LITMUS, LOCK_READS_FROM,
                    ORDER, SLEPT, K, Program, R, START, X, lock_handoff)


class A64:
    def __init__(self, program):
        self.code = [[] for _ in set(program.thread)]
        self.symbols = {word: word.replace("~", "line_") for word in program.words}
        self.init = [f"{self.symbols[word]}=0" for word in program.words]
        self.regs = {}
        self.success = []
        self.values = {i: i + 1 for i in itertools.chain.from_iterable(program.writes.values())}
        self.values[START] = 0
        next_reg = [0] * len(self.code)

        def reg(initial=None, prefix="W"):
            n = next_reg[t]
            next_reg[t] += 1
            if initial is not None:
                self.init.append(f"{t}:{prefix}{n}={initial}")
            return f"{prefix}{n}"

        addresses = {}
        for i, (op, word, order) in enumerate(program.ops):
            t, step = program.thread[i], program.step[i]
            kind = program.kinds[step]
            if (t, word) not in addresses:
                addresses[t, word] = reg(self.symbols[word], "X")
            addr = f"[{addresses[t, word]}]"
            code = self.code[t]
            if kind == "K" and op == "X" or kind == "E":
                code.append("DMB ISH")
            acq, rel = order in ("acq", "sc"), order in ("rel", "sc")
            if op in "RX":
                dst = reg()
                self.regs[i] = f"{t}:{dst}"
                load = ("LDAXR" if acq else "LDXR") if op == "X" else ("LDAR" if acq else "LDR")
                code.append(f"{load} {dst},{addr}")
            if op == "X":
                src, status = reg(self.values[i]), reg()
                code.append(f"{'STLXR' if rel else 'STXR'} {status},{src},{addr}")
                self.success.append(f"{t}:{status}=0")
            elif op == "W":
                src = reg(self.values[i])
                code.append(f"{'STLR' if rel else 'STR'} {src},{addr}")
            elif kind == "K":
                code.append("DMB ISH")

    def outcomes(self, reads):
        locations = {**self.regs, **self.symbols}
        choices = [tuple(sorted(f"{locations[r]}={self.values[w]}" for r, w in rf.items())) for rf in reads]
        if not choices:
            raise ValueError("litmus has no candidate outcomes")
        return " \\/\n".join("(" + " /\\ ".join(rf) + ")" for rf in sorted(set(choices)))

    def text(self, name, want):
        return render(name, self.init, self.code, want, self.success)


def render(name, init, code, want, success=()):
    columns = [f"P{i}" for i in range(len(code))]
    rows = [" | ".join(row) + ";" for row in itertools.zip_longest(*code, fillvalue="")]
    pre = "\n".join((f"AArch64 {name}", "{", ";\n".join(init) + ";", "}", " | ".join(columns) + ";", *rows))
    filter_ = "filter (" + " /\\ ".join(success) + ")\n" if success else ""
    test = f"{pre}\n{filter_}exists ({want})\n"
    # herd's initial and final states name the whole register even for W instructions.
    return re.sub(r"(\d+:)W(\d+)", r"\1X\2", test)


def not_ordered(program):
    # The projection of all cyclic witnesses, without asking Python which
    # witnesses the architecture permits. The writes have distinct values.
    linear, cyclic = set(), {}
    for rf, mo in program.executions():
        # A plain store can leave the same register values under two write
        # orders. Include final memory to distinguish the witnesses here.
        outcome = {**rf, **{word: writes[-1] for word, writes in mo.items() if writes}}
        key = frozenset(outcome.items())
        if program.one_order(rf, mo):
            linear.add(key)
        else:
            cyclic[key] = outcome
    if linear & cyclic.keys():
        raise ValueError("read projection loses modification-order information")
    return cyclic.values()


def cases():
    for name, threads, reads, verdicts in LITMUS:
        yield name, Program(*threads), [reads], verdicts[2]
    for release, acquire, stale in LAST_OWNER_ORDERS:
        program = lock_handoff(release, acquire)
        prefix = f"last owner {release}/{acquire}"
        yield f"{prefix}, newest", program, [{**LOCK_READS_FROM, 6: 3}], True
        yield f"{prefix}, older", program, [{**LOCK_READS_FROM, 6: 0}], stale
        if not stale:
            yield f"{prefix}, initial", program, [{**LOCK_READS_FROM, 6: START}], False
    for name, threads, verdicts in ORDER:
        program = Program(*threads)
        yield name, program, not_ordered(program), verdicts[2]
    taker = [X("y", "acq"), X("x", "sc")]
    for name, giver, old in HANDED:
        yield f"handoff {name}", Program(giver, taker), [{2: 1, 3: START}], old
    for name, threads in [("load of a known value is late", KNOWN), ("acquire of an own store", BUFFERED)]:
        program = Program(*threads)
        yield name, program, not_ordered(program), True
    for first, second, old in SLEPT:
        yield f"futex compare after x {first}, y {second}", Program([X("x", first), X("y", second)], [R("y", "acq"), K("x")]), [{2: 1, 4: START}], old


def instructions(objdump, path):
    text = subprocess.check_output([objdump, "-d", "--no-show-raw-insn", path], text=True)
    current, found = "", {}
    for line in text.splitlines():
        if m := re.fullmatch(r"[0-9a-f]+ <(.+)>:", line):
            current = m[1]
        elif m := re.match(r"^\s*[0-9a-f]+:\s+(\w+)\s+(.*)", line):
            found.setdefault(current, []).append((m[1].upper(), m[2].split("//")[0].strip()))
    return found


def family(body, wanted):
    for op, operands in body:
        if op == wanted and (wanted != "SWPA" or not re.search(r"^\w+,\s*wzr\s*,", operands)):
            print(f"emitted {op} {operands}")
            return op
    raise SystemExit(f"did not find {wanted} in {body}")


FRAGMENTS = dict(sem_post=False, sem_post_no_release=True, cas_release=False, cas_relaxed=True,
                 swpa_acquires=False, swp_drops_acquire=True, ldar_keeps_release=False, ldapr_reorders_release=True)


def build_cases(args, directory):
    sem = instructions(args.objdump, args.objects / "sem.o")["sem_post"]
    once = instructions(args.objdump, args.objects / "thread_sync_extra.o")["__pthread_once"]
    # Both halves must name the same word in the actual function. Only the
    # successful path is replayed, not the compare, retries or syscall.
    for i, (op, operands) in enumerate(sem):
        if op != "LDAXR":
            continue
        matching = [(p, a) for p, a in sem[i + 1:i + 12] if p == "STLXR" and a[a.index("["):] == operands[operands.index("["):]]
        if matching:
            acquire = family(sem[i:i + 1], "LDAXR")
            release = family(matching, "STLXR")
            break
    else:
        raise SystemExit("sem_post does not emit an LDAXR/STLXR pair on one address")
    rcsc = family(once, "LDAR")
    # These features are deliberately not enabled in the production target.
    out = directory / "arm-lowering.o"
    subprocess.run(["rustc", "--edition=2024", "--crate-type=lib", "--emit=obj", "-Copt-level=3", "-Cpanic=abort",
                    "-Ctarget-feature=-outline-atomics,+lse,+rcpc", "-o", out,
                    pathlib.Path(__file__).with_name("arm-lowering.rs")], check=True)
    extra = instructions(args.objdump, out)
    cas = family(extra["cas"], "CAS")
    casl = family(extra["cas_release"], "CASL")
    swpa = family(extra["swap_acquire"], "SWPA")
    rcpc = family(extra["load_acquire"], "LDAPR")

    # Message passing in orders: a payload written before release must be
    # visible after acquiring the published word. Use unique values.
    init = ["d=0", "f=0", "0:X1=d", "0:X2=f", "1:X1=d", "1:X2=f", "0:W0=1", "0:W3=0", "1:W3=2"]
    read = [f"{rcsc} W4,[X2]", "LDR W5,[X1]"]
    for tag, r, allowed in (("sem_post", release, False), ("sem_post_no_release", "STXR", True)):
        write = ["STR W0,[X1]", f"{acquire} W3,[X2]", f"{r} W4,W0,[X2]"]
        yield tag, render(tag, init, [write, read], "1:W4=1 /\\ 1:W5=0", ["0:W4=0"]), allowed
    for tag, op, allowed in (("cas_release", casl, False), ("cas_relaxed", cas, True)):
        write = ["STR W0,[X1]", f"{op} W3,W0,[X2]"]
        yield tag, render(tag, init, [write, read], "1:W4=1 /\\ 1:W5=0", ["0:W3=0"]), allowed
    write = ["STR W0,[X1]", "STLR W0,[X2]"]
    for tag, op, allowed in (("swpa_acquires", swpa, False), ("swp_drops_acquire", "SWP", True)):
        read_swap = [f"{op} W3,W4,[X2]", "LDR W5,[X1]"]
        yield tag, render(tag, init, [write, read_swap], "1:W4=1 /\\ 1:W5=0"), allowed
    for tag, load, allowed in (("ldar_keeps_release", rcsc, False), ("ldapr_reorders_release", rcpc, True)):
        init = ["x=0", "y=0", "0:X1=x", "0:X2=y", "1:X1=y", "1:X2=x", "0:W0=1", "1:W0=1"]
        code = [["STLR W0,[X1]", f"{load} W3,[X2]"]] * 2
        yield tag, render(tag, init, code, "0:W3=0 /\\ 1:W3=0"), allowed


def run(herd, files, directory, *, condition_only=False):
    if condition_only:
        herd = [*herd, "-speedcheck", "fast"]
    result = subprocess.run([*herd, *(str(file) for file in files)], cwd=directory, capture_output=True, text=True)
    if result.returncode or result.stderr:
        raise SystemExit(f"herd exit {result.returncode}: {result.stderr}\n{result.stdout[-2000:]}")
    observations = {}
    for line in result.stdout.splitlines():
        if not re.match(r"^\s*Observation\b", line):
            continue
        m = re.fullmatch(r"Observation (\S+) (Never|Sometimes|Always) ([0-9]+) ([0-9]+)", line)
        if not m:
            raise SystemExit(f"bad herd observation: {line}")
        name, verdict, yes, no = m.groups()
        yes, no = int(yes), int(no)
        wrong_listing = yes + no == 0 or (verdict == "Always") != (no == 0)
        if name in observations or (not condition_only and wrong_listing) or (verdict == "Never") != (yes == 0):
            raise SystemExit(f"bad herd observation: {line}")
        observations[name] = (yes, no)
    requested = {file.stem for file in files}
    if len(requested) != len(files) or observations.keys() != requested:
        raise SystemExit(f"missing or unexpected herd reports: {observations.keys() ^ requested}")
    return observations


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--herd", default="herd7")
    cli.add_argument("--models", type=pathlib.Path, help="matching herdtools7 herd/libdir")
    cli.add_argument("--objects", type=pathlib.Path, help="native AArch64 release build's unit objects directory")
    cli.add_argument("--objdump", default="objdump")
    transfer = cli.add_mutually_exclusive_group()
    transfer.add_argument("--emit-dir", type=pathlib.Path, help="only emit the eight disassembly-based litmus files")
    transfer.add_argument("--fragment-dir", type=pathlib.Path, help="read those files instead of running local disassembly")
    args = cli.parse_args()
    if args.emit_dir and not args.objects or args.fragment_dir and args.objects:
        cli.error("--emit-dir needs --objects; --fragment-dir replaces --objects")
    with tempfile.TemporaryDirectory(prefix="velc-herd-") as directory:
        directory = pathlib.Path(directory)
        fragments = args.fragment_dir.resolve() if args.fragment_dir else None
        if args.objects:
            fragments = args.emit_dir or directory
            fragments.mkdir(parents=True, exist_ok=True)
            made = {}
            for tag, test, allowed in build_cases(args, directory):
                (fragments / f"{tag}.litmus").write_text(test)
                made[tag] = allowed
            if made != FRAGMENTS:
                raise SystemExit("unexpected disassembly-based litmus set")
            if args.emit_dir:
                return 0
        files, last_owner, expected = [], [], {}
        for i, (name, program, reads, allowed) in enumerate(cases()):
            tag = f"velc{i}"
            file = directory / f"{tag}.litmus"
            asm = A64(program)
            file.write_text(asm.text(tag, asm.outcomes(reads)))
            (last_owner if name.startswith("last owner ") else files).append(file)
            expected[tag] = name, bool(allowed)
        if fragments:
            for tag, allowed in FRAGMENTS.items():
                files.append(fragments / f"{tag}.litmus")
                expected[tag] = tag, allowed
        executable = shutil.which(args.herd)
        if not executable:
            cli.error(f"cannot execute {args.herd}")
        model = args.models.resolve() / "aarch64.cat" if args.models else "aarch64.cat"
        command = [str(pathlib.Path(executable).resolve()), "-model", str(model)]
        if args.models:
            command += ["-I", str(args.models.resolve())]
        # herd searches its current directory before -I for included CAT
        # files. This private directory contains only generated test data.
        observations = run(command, files, directory)
        # Each fixed chain has a required newest-value witness. In predicate
        # mode a forbidden outcome can report Never 0 0 without listing other states.
        observations.update(run(command, last_owner, directory, condition_only=True))
    if observations.keys() != expected.keys():
        raise SystemExit(f"missing or unexpected herd reports: {observations.keys() ^ expected.keys()}")
    good = True
    for tag, (name, allowed) in expected.items():
        yes, no = observations[tag]
        match = bool(yes) == allowed
        good &= match
        print(f"{'ok' if match else 'FAIL'} {name}: {yes} positive, {no} negative; expected {'allowed' if allowed else 'forbidden'}")
    print(f"{len(expected)} Arm litmus tests")
    return not good


if __name__ == "__main__":
    raise SystemExit(main())
