#!/usr/bin/env python3
"""Run the shipped locks under every order that the memory model allows.

usage: orders.py --verus DIR --out DIR [--jobs N] [TEST ...]

The Verus proofs speak about one word at a time. This check covers what they
leave to an argument: the memory orders between two words, and that an owner
sees what the last one wrote. The sources are those that ship; the only
changes are in `sources` below: loom's atomics, a model of the futex calls and
fewer spins. It is an exhaustive search for the given threads, complete for two
and with a bound of four preemptions for three, and not a proof for any number.
Each wrong version in ROWS must be found out.
"""
import argparse
import concurrent.futures as futures
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
HERE = ROOT / "verification/orders"
TESTS = ["lock2", "lock3", "stream2", "stream3", "mutex2", "mutex3"]
# File, right, wrong, tests that must fail.
LOCK, STREAM, NORMAL = "velc-lock/src/lib.rs", "velc-stdio/src/stream_lock.rs", "velc-wait/src/normal.rs"
ROWS = [
    (LOCK, "FREE, HELD, Ordering::Acquire", "FREE, HELD, Ordering::Relaxed", ["lock2"]),
    (LOCK, "a, AWAITED, Ordering::Acquire", "a, AWAITED, Ordering::Relaxed", ["lock2"]),
    (LOCK, "a, FREE, Ordering::Release", "a, FREE, Ordering::Relaxed", ["lock2"]),
    (STREAM, "a, 0, id, Ordering::Acquire", "a, 0, id, Ordering::Relaxed", ["stream2"]),
    (STREAM, "a, 0, Ordering::Release", "a, 0, Ordering::Relaxed", ["stream2"]),
    (NORMAL, "held, 0, want, Acquire", "held, 0, want, Relaxed", ["mutex2"]),
    (NORMAL, "held, 0, Release", "held, 0, Relaxed", ["mutex2"]),
    # The mark alone does not tell about every sleeping thread.
    (NORMAL, "exit_wakes(unlock_wakes(old), waiting)", "unlock_wakes(old)", ["mutex3"]),
]


def replace(text, *changes):
    for right, wrong in changes:
        if text.count(right) != 1:
            raise SystemExit(f"stale change: {right!r} occurs {text.count(right)} times")
        text = text.replace(right, wrong)
    return text


def function(text, name):
    start = re.search(rf"^fn {name}\(", text, re.M).start()
    return text[start:re.compile(r"^(\S.*)?\}\n", re.M).search(text, start).end()]


def sources(tree, row=None):
    """The files of src/velc, made from the shipped sources."""
    def read(name):
        text = (ROOT / "crates" / name).read_text()
        if row and row[0] == name:
            text = replace(text, (row[1], row[2]))
        return text.replace("core::sync::atomic", "loom::sync::atomic")
    tree.mkdir(parents=True)
    for name in ("proof", "word"):
        (tree / f"{name}.rs").write_text(read(f"velc-lock/src/{name}.rs"))
    pause = ("core::hint::spin_loop();", "loom::thread::yield_now();")
    lock = read(LOCK)
    lock = replace(lock[:lock.index("#[repr(transparent)]")], pause, ("SPINS: u32 = 100", "SPINS: u32 = 1"))
    (tree / "lock.rs").write_text("\n".join(l for l in lock.splitlines() if not l.startswith("//!")) + """
fn futex(a: &AtomicI32, _: usize, value: i32) { crate::kernel::wait_signed(a, value); }
fn wake(a: *const AtomicI32) { crate::kernel::wake(a.addr(), 1); }
pub fn new() -> AtomicI32 { AtomicI32::new(FREE) }
pub fn with(a: &AtomicI32, _: u32, inside: &dyn Fn()) {
    if !try_owned(a) { wait_owned(a); }
    inside();
    release_owned(a);
}
""")
    stream = read(STREAM)
    stream = replace(stream[:stream.index("unsafe extern")], ('#[path = "../../velc-lock/src/proof.rs"]', '#[path = "proof.rs"]'))
    (tree / "stream.rs").write_text(stream + """
fn futex(a: &AtomicU32, operation: usize, value: u32) {
    if operation == 128 { crate::kernel::wait(a, value); } else { crate::kernel::wake(a as *const AtomicU32 as usize, 1) }
}
pub fn new() -> AtomicU32 { AtomicU32::new(0) }
pub fn with(a: &AtomicU32, id: u32, inside: &dyn Fn()) {
    if !attempt(a, id, live_marked(a)).0 { contend(a, id, live_marked(a)); }
    inside();
    give_back(a, live_marked(a), owned_by_caller(live_marked(a)));
}
""")
    unit = read("velc-wait/src/standalone.rs")
    normal = replace(read(NORMAL), ("held.as_ptr().addr()", "core::ptr::from_ref(held).addr()"))
    (tree / "normal.rs").write_text(normal)
    names = ("mark", "exit_wakes", "unlock_wakes", "wait_retry")
    (tree / "wait.rs").write_text("""use loom::sync::atomic::AtomicU32;
use vstd::prelude::*;
#[path = "proof.rs"]
mod proof;
#[path = "normal.rs"]
mod normal;
pub struct Timespec;
const SPINS: u32 = 1;
verus! {
""" + "".join(function(unit, n) for n in names) + """}
fn pause() { loom::thread::yield_now(); }
fn wait_word(a: &AtomicU32, value: u32, _: *const Timespec, _: u32, _: bool) -> i32 { crate::kernel::wait(a, value) }
fn wake_at(address: usize, count: u32, _: bool) { crate::kernel::wake(address, count as usize) }
pub fn new() -> (AtomicU32, AtomicU32) { (AtomicU32::new(0), AtomicU32::new(0)) }
pub fn with((held, waiters): &(AtomicU32, AtomicU32), id: u32, inside: &dyn Fn()) {
    if let Err(seen) = normal::acquire(held, waiters, id) {
        assert_eq!(normal::queue(held, waiters, id, seen, core::ptr::null(), false), 0);
    }
    inside();
    normal::release(held, waiters, false);
}
""")


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--verus", required=True, type=pathlib.Path)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("tests", nargs="*")
    args = cli.parse_args()
    out, verus = args.out.resolve(), args.verus.resolve()
    out.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "RUSTFLAGS": f"--cfg loom --extern vstd={verus}/libvstd.rlib -L dependency={verus}",
           "CARGO_TARGET_DIR": str(out / "target")}

    def build(name, row=None):
        tree = out / name
        shutil.rmtree(tree, ignore_errors=True)
        shutil.copytree(HERE, tree)
        sources(tree / "src/velc", row)
        run = subprocess.run(["cargo", "build", "--release", "--locked", "--quiet"], cwd=tree, env=env, text=True, capture_output=True)
        if run.returncode:
            raise SystemExit(f"{name} does not compile:\n{run.stderr[-4000:]}")
        shutil.copy(out / "target/release/velc-orders", tree / "check")
        return tree / "check"

    def check(program, test, wrong):
        run = subprocess.run([program, test], text=True, capture_output=True)
        found = re.search(r"deadlock|Causality violation|Concurrent (?:read|write)|assertion", run.stderr)
        if wrong is None:
            return test, None if run.returncode == 0 else run.stderr[-1500:]
        return f"{wrong[1]!r} -> {wrong[2]!r}", None if run.returncode and found else "accepted: " + run.stderr[-500:]

    good = build("shipped")
    todo = [(good, t, None) for t in args.tests or TESTS]
    if not args.tests:
        todo += [(build(f"wrong{i}", row), t, row) for i, row in enumerate(ROWS) for t in row[3]]
    bad = 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        for what, problem in pool.map(lambda t: check(*t), todo):
            bad += bool(problem)
            if problem:
                print(f"FAIL {what}: {problem}")
    print(f"{len(args.tests or TESTS)} tests, {len(todo) - len(args.tests or TESTS)} wrong versions, {bad} failed")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
