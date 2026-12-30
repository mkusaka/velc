#!/usr/bin/env python3
"""Run the named Python litmus cases using herd7 and its upstream Arm model.

One loop-free successful exclusive pair stands for each exchange. No failed
store-exclusive attempts, mixed sizes, or OS execution are explored here.
"""
import argparse
import itertools
import pathlib
import re
import subprocess
import tempfile

from litmus import BUFFERED, HANDED, KNOWN, LITMUS, ORDER, SLEPT, K, Program, R, START, X


class A64:
    def __init__(self, program):
        self.code = [[] for _ in set(program.thread)]
        symbols = {word: word.replace("~", "line_") for word in program.words}
        self.init = [f"{symbols[word]}=0" for word in program.words]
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
                addresses[t, word] = reg(symbols[word], "X")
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
        choices = [tuple(f"{self.regs[r]}={self.values[w]}" for r, w in sorted(rf.items())) for rf in reads]
        if not choices:
            raise ValueError("litmus has no candidate outcomes")
        return " \\/\n".join("(" + " /\\ ".join(rf) + ")" for rf in sorted(set(choices)))

    def text(self, name, want):
        columns = [f"P{i}" for i in range(len(self.code))]
        instructions = [" | ".join(row) + ";" for row in itertools.zip_longest(*self.code, fillvalue="")]
        filter_ = "filter (" + " /\\ ".join(self.success) + ")\n" if self.success else ""
        return f"AArch64 {name}\n{{\n" + ";\n".join(self.init) + ";\n}\n" + " | ".join(columns) + ";\n" + "\n".join(instructions) + f"\n{filter_}exists ({want})\n"


def not_ordered(program):
    # The projection of all cyclic witnesses, without asking Python which
    # witnesses the architecture permits. The writes have distinct values.
    return [rf for rf, mo in program.executions() if not program.one_order(rf, mo)]


def cases():
    for name, threads, reads, verdicts in LITMUS:
        yield name, Program(*threads), [reads], verdicts[2]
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


def run(herd, files):
    result = subprocess.run([*herd, *(str(file) for file in files)], capture_output=True, text=True, check=True)
    if result.stderr:
        raise SystemExit(result.stderr)
    observations = {}
    for m in re.finditer(r"^Observation (\S+) (Never|Sometimes|Always) (\d+) (\d+)$", result.stdout, re.M):
        name, verdict, yes, no = m.groups()
        if name in observations or int(yes) + int(no) == 0 or (verdict == "Never") != (int(yes) == 0):
            raise SystemExit(f"bad herd observation: {m[0]}")
        observations[name] = (int(yes), int(no))
    return observations


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--herd", default="herd7")
    cli.add_argument("--models", type=pathlib.Path, help="matching herdtools7 herd/libdir")
    args = cli.parse_args()
    command = [args.herd, "-model", "aarch64.cat"]
    if args.models:
        command += ["-I", str(args.models)]
    with tempfile.TemporaryDirectory(prefix="velc-herd-") as directory:
        files, expected = [], {}
        for i, (name, program, reads, allowed) in enumerate(cases()):
            tag = f"velc{i}"
            file = pathlib.Path(directory) / f"{tag}.litmus"
            asm = A64(program)
            file.write_text(asm.text(tag, asm.outcomes(reads)))
            files.append(file)
            expected[tag] = name, bool(allowed)
        observations = run(command, files)
    if observations.keys() != expected.keys():
        raise SystemExit(f"missing or unexpected herd reports: {observations.keys() ^ expected.keys()}")
    good = True
    for tag, (name, allowed) in expected.items():
        yes, no = observations[tag]
        match = bool(yes) == allowed
        good &= match
        print(f"{'ok' if match else 'FAIL'} {name}: {yes} positive, {no} negative; expected {'allowed' if allowed else 'forbidden'}")
    print(f"{len(expected)} named Arm litmus tests")
    return not good


if __name__ == "__main__":
    raise SystemExit(main())
