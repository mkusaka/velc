#!/usr/bin/env python3
"""A solver for Verus that answers from memory what Z3 has answered before.

VERUS_Z3_PATH points here, Z3 is the real solver and Z3_CACHE a directory. Verus
sends commands and waits for the echo of <<DONE>>. The key of an answer is the
digest of the solver and of every byte that it got since its start, so an answer is
used only for the same question after the same history. Only answers without "sat",
"unknown", "timeout" or an error are kept. Z3_CACHE/count gets one line for each process:
answers from memory, answers from Z3.
"""
import hashlib
import os
import pathlib
import subprocess
import sys

DONE = b'(echo "<<DONE>>")\n'
Z3, STORE = os.environ["Z3"], pathlib.Path(os.environ["Z3_CACHE"])
if sys.argv[1:] != ["-smt2", "-in"]:
    os.execv(Z3, [Z3, *sys.argv[1:]])
STORE.mkdir(parents=True, exist_ok=True)
state = hashlib.sha256(hashlib.sha256(pathlib.Path(Z3).read_bytes()).digest())
history, solver, hits, asked = [], None, 0, 0


def ask(text):
    solver.stdin.write(text)
    solver.stdin.flush()
    lines = []
    while (line := solver.stdout.readline()) != b"<<DONE>>\n":
        if not line:
            sys.exit("the solver died")
        lines.append(line)
    return b"".join(lines)


part = []
while line := sys.stdin.buffer.readline():
    part.append(line)
    if line != DONE:
        continue
    text = b"".join(part)
    part = []
    state.update(text)
    place = STORE / state.hexdigest()
    if solver is None and place.exists():
        answer = place.read_bytes()
        history.append(text)
        hits += 1
    else:
        if solver is None:
            solver = subprocess.Popen([Z3, "-smt2", "-in"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
            for old in history:
                ask(old)
        answer = ask(text)
        asked += 1
        if not any(line.strip() in (b"sat", b"unknown", b"timeout") or line.startswith(b"(error") for line in answer.splitlines()):
            new = place.with_suffix(f".{os.getpid()}")
            new.write_bytes(answer)
            new.replace(place)
    sys.stdout.buffer.write(answer + b"<<DONE>>\n")
    sys.stdout.buffer.flush()
if solver:
    solver.stdin.close()
    solver.wait()
with open(STORE / "count", "a") as out:
    out.write(f"{hits} {asked}\n")
