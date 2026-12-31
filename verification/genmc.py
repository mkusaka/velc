#!/usr/bin/env python3
"""Bounded GenMC checks, from the same shipped-source extraction as orders.py."""
import argparse
import concurrent.futures
import os
import pathlib
import re
import shutil
import subprocess
import time

from orders import COND, EXTRA, LOCK, NORMAL, ROWS, STREAM, SYNC, functions, replace, sources, structure

HERE = pathlib.Path(__file__).resolve().with_suffix("")
ROOT = HERE.parent.parent
# Docker Hub upstream genmc/genmc:v0.20.0, linux/amd64 manifest.
IMAGE = "genmc/genmc@sha256:a01682f5a7ec385efc4415f536b0afcafc47523a987af036dae62169c04fa709"
MODELS = ("rc11", "imm")
TESTS = ("lock", "stream", "mutex", "cond", "sem", "barrier", "once", "shared", "retire", "futex")
SEM = "velc-sem/src/standalone.rs"
MUTANTS = {
    "lock": (LOCK, "a, FREE, Ordering::Release", "a, FREE, Ordering::Relaxed"),
    "stream": (STREAM, "a, 0, Ordering::Release", "a, 0, Ordering::Relaxed"),
    "mutex": (NORMAL, "swap_at(p, Release,", "swap_at(p, Relaxed,"),
    "cond": (COND, "kernel_wake(at, 129, 1,", "kernel_wake(at, 129, 0,"),
    "sem": (SEM, "_e = kernel_wake(at, op & !128, n,", "_e = kernel_wake(at, op & !128, 0,"),
    "barrier": (EXTRA, "rouse(name_of(&b.phase), barrier_wake(op));", ""),
    "once": (EXTRA, "a, new, Release", "a, new, Relaxed"),
    "shared": (SYNC, "word, old, next, Ordering::Release", "word, old, next, Ordering::Relaxed"),
    "retire": next(row[:3] for row in ROWS if "retire2" in row[3]),
}


def semaphore(row):
    text = (ROOT / "crates" / SEM).read_text()
    if row and row[0] == SEM:
        text = replace(text, row[1:3])
    # Keep one probe before parking so the global loop bound can reach the futex.
    text = replace(text, ("let mut spins = 100u32;", "let mut spins = 1u32;"))
    return """use core::{mem::MaybeUninit, ptr};
use vstd::{atomic::{PAtomicU32, PermissionU32}, invariant::open_atomic_invariant, prelude::*};
struct Shared;
struct Me;
struct Past;
struct Names;
struct Queue;
""" + structure(text, "Sem") + structure(text, "Timespec") + functions(text,
        "count take publish park_marker deadline_error deadline malformed wait_op retry word kernel_wake cancel_state cancellation_point hold_cancellation"
        " allow_cancellation wait_once park wake read read_waiters try_take post wait_for_token leave") + """
fn set_errno(_: i32) {}
fn pause() {}
unsafe fn pthread_testcancel() {}
unsafe fn pthread_setcancelstate(_: i32, out: *mut i32) { unsafe { out.write(0) }; }
fn futex(at: *mut u32, op: usize, n: u32) -> i32 {
    crate::kernel::wake_flag(at.addr(), n as usize, op & 128 != 0)
}
fn kernel_wait(at: *mut u32, op: usize, value: u32, deadline: *const Timespec, _: Tracked<()>) -> i32 {
    crate::kernel::wait_flag(unsafe { &*at.cast() }, value, op & 128 != 0, !deadline.is_null())
}
pub const fn new() -> Sem {
    Sem { value: PAtomicU32::new(0).0, waiters: PAtomicU32::new(0).0, flag: 128, rest: [MaybeUninit::uninit(); 5] }
}
pub fn put(s: &Sem) { assert!(post(s, Tracked::assume_new(), Tracked::assume_new()).0); }
pub fn take_one(s: &Sem) { assert_eq!(wait_for_token(s, ptr::null(), Tracked::assume_new(), Tracked::assume_new()).0, 0); }
pub fn tokens(s: &Sem) -> u32 { count(read(s, Tracked::assume_new()).0) }
"""


def inputs(tree, row=None):
    tree.mkdir()
    for name in ("harness.rs", "futex.rs"):
        shutil.copy(HERE / name, tree)
    sources(tree / "velc", row if row and row[0] != SEM else None)

    def rewrite(name, *changes):
        file = tree / "velc" / f"{name}.rs"
        file.write_text(replace(file.read_text(), *changes))

    rewrite("wait", ("crate::backend::thread_local! { static TID: core::cell::Cell<u32> = core::cell::Cell::new(0); }", ""),
            ("let id = TID.with(|t| t.get());\n    assert!(id != 0, \"assertion: model TID not set\");\n    id", "crate::kernel::tid() + 1"),
            ("    TID.with(|t| t.set(id));\n", ""),
            ("fn new_mutex()", "const fn new_mutex()"),
            ("pub fn new() -> Self", "pub const fn new() -> Self"),
            ("pub fn new() -> Mutex", "pub const fn new() -> Mutex"),
            ("let zero = || AtomicU32::new(0);", "const fn zero() -> AtomicU32 { AtomicU32::new(0) }"),
            ("fn wait_word(a: &AtomicU32, value: u32, _: *const Timespec, _: u32, _: bool) -> i32 { crate::kernel::wait(a, value) }",
             "fn wait_word(a: &AtomicU32, value: u32, ts: *const Timespec, _: u32, shared: bool) -> i32 { crate::kernel::wait_mutex(a, value, !shared, !ts.is_null()) }"),
            ("fn wake_at(address: usize, count: u32, _: bool) { crate::kernel::wake(address, count as usize) }",
             "fn wake_at(address: usize, count: u32, shared: bool) { crate::kernel::wake_flag(address, count as usize, !shared); }"))
    # The interpreter treats a promoted bytewise memset followed by a pointer
    # load as mixed-size. Initialize the same unpublished waiter field by field.
    waiter = (ROOT / "crates/velc-wait/src/standalone.rs").read_text()
    start = waiter.index("    let mut w = Waiter {")
    initializer = waiter[start:waiter.index("\n    let until", start)]
    rewrite("wait", (initializer, """    #[cfg(not(genmc_imm))]
    let mut storage = core::mem::MaybeUninit::<Waiter>::uninit();
    #[cfg(not(genmc_imm))]
    let w = storage.as_mut_ptr();
    #[cfg(genmc_imm)]
    let w = {
        use core::{cell::UnsafeCell, mem::MaybeUninit};
        struct Slot(UnsafeCell<MaybeUninit<Waiter>>);
        // Each of the two harness threads lends its own slot for one wait at a time.
        unsafe impl Sync for Slot {}
        static SLOTS: [Slot; 2] = [const { Slot(UnsafeCell::new(MaybeUninit::uninit())) }; 2];
        SLOTS[crate::kernel::tid() as usize].0.get().cast::<Waiter>()
    };
    unsafe {
        (&raw mut (*w).links.prev).write_volatile(ptr::null_mut());
        (&raw mut (*w).links.next).write_volatile(ptr::null_mut());
        (&raw mut (*w).links.left).write_volatile(ptr::null_mut());
        // AtomicU32 has u32's memory layout. Avoid temporary LLVM allocations
        // for AtomicU32::new when an IMM waiter reenters after a timeout.
        (&raw mut (*w).ready).cast::<u32>().write_volatile(SHUT);
        (&raw mut (*w).state).cast::<u32>().write_volatile(WAITING);
    }"""),
            ("(&raw mut w).cast::<Links>()", "w.cast::<Links>()"),
            ("&w.ready,\n        &w.state,", "unsafe { &(*w).ready },\n        unsafe { &(*w).state },"),
            ("let left = AtomicU32::new(1);", """#[cfg(not(genmc_imm))]
    let left_storage = AtomicU32::new(1);
    #[cfg(not(genmc_imm))]
    let left = &left_storage;
    #[cfg(genmc_imm)]
    let left = {
        // Only the single signaling thread lends this counter in this scenario.
        static LEFT: AtomicU32 = AtomicU32::new(1);
        &LEFT
    };"""),
            ("&left,\n        (&raw const left).cast_mut(),", "left,\n        ptr::from_ref(left).cast_mut(),"))
    rewrite("queue", ("pub(super) fn new() -> Self", "pub(super) const fn new() -> Self"),
            *((f"let ({fields}) = ({loads});\n    ptr_mut_write(node, Tracked(p), Links {{ prev, next, left }});",
               f"let ({fields}) = ({loads});\n    unsafe {{ write_links(node, Links {{ prev, next, left }}) }};")
              for fields, loads in (("prev, left", "old.prev, old.left"), ("next, left", "old.next, old.left"),
                                    ("prev, next", "old.prev, old.next"))),
            ("ptr_mut_write(node, Tracked(&mut own), Links { prev: last, next: core::ptr::null_mut(), left: core::ptr::null_mut() });",
             "unsafe { write_links(node, Links { prev: last, next: core::ptr::null_mut(), left: core::ptr::null_mut() }) };"))
    with (tree / "velc/queue.rs").open("a") as queue:
        queue.write("""
// The queue gate covers all three stores. Preserve pointer width instead of
// promoting a Links copy to individual byte accesses in the interpreter.
unsafe fn write_links(node: *mut Links, links: Links) {
    unsafe {
        (&raw mut (*node).prev).write_volatile(links.prev);
        (&raw mut (*node).next).write_volatile(links.next);
        (&raw mut (*node).left).write_volatile(links.left);
    }
}
""")
    rewrite("vm", ("crate::backend::lazy_static! {\n    static ref WORDS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];\n}",
                   "static WORDS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];"), ("] = &*WORDS;", "] = &WORDS;"))
    rewrite("sync", ("pub fn new(shared:", "pub const fn new(shared:"),
            ("crate::kernel::wake(a.addr(), value as usize); return 0;", "return crate::kernel::wake_flag(a.addr(), value as usize, operation & 128 != 0) as isize;"),
            ("-crate::kernel::wait(unsafe { &*a }, value) as isize", "-crate::kernel::wait_flag(unsafe { &*a }, value, operation & 128 != 0, false) as isize"))
    rewrite("extra", ("pub fn new_barrier(", "pub const fn new_barrier("),
            ("let zero = || AtomicU32::new(0);", "const fn zero() -> AtomicU32 { AtomicU32::new(0) }"),
            ("crate::kernel::wake(a.addr(), value as usize)", "crate::kernel::wake_flag(a.addr(), value as usize, operation & 128 != 0);"),
            ("crate::kernel::wait(unsafe { &*a }, value)", "crate::kernel::wait_flag(unsafe { &*a }, value, operation & 128 != 0, false)"))
    (tree / "velc/sem.rs").write_text(semaphore(row))


def llvm19(text):
    # LLVM 23 makes both lifetime markers cover the allocation, without the
    # size operand. LLVM 19 represents the same lifetime with size -1.
    life = r"(@llvm\.lifetime\.(?:start|end)\.p\d+\()ptr\b"
    text = re.sub(r"(\bdeclare void )" + life, r"\1\2i64 immarg, ptr", text)
    text = re.sub(r"(\bcall void )" + life, r"\1\2i64 -1, ptr", text)
    # These optimizer summaries do not change the atomic operands.
    text = re.sub(r"\bicmp samesign ", "icmp ", text)
    text = re.sub(r"\bcaptures\([^()]*\)\s*", "", text)
    return re.sub(r"\bmemory\([^()]*\btarget_mem:[^()]*\)\s*", "", text)


def build(tree, case, plan, wrong, verus, out, model):
    flavor = "wrong" if wrong else str(plan)
    file = out / f"{case}-{flavor}.ll"
    flags = ["--cfg", "genmc_bad_queue"] if wrong and case == "futex" else []
    if model == "imm":
        flags += ["--cfg", "genmc_imm"]
    if case == "sem":
        flags += ["--cfg", "genmc_sem"]
    if case == "sem" or (case == "once" and model == "imm"):
        flags += ["--cfg", "genmc_native_gate"]
    subprocess.run(["rustc", "--edition=2024", "--crate-type=lib", "--crate-name=velc_genmc", "--emit=llvm-ir",
                    f"-Copt-level={1 if case in ('barrier', 'sem') else 2}", "-Cpanic=abort", "-Cdebuginfo=1", "-o", file,
                    "--extern", f"vstd={verus}/libvstd.rlib", "-L", f"dependency={verus}",
                    *flags, tree / "harness.rs"], cwd=ROOT,
                   env={**os.environ, "VELC_GENMC_CASE": case, "VELC_GENMC_PLAN": str(plan)}, check=True)
    # The Rust compiler uses newer optimizer annotations than the pinned
    # image's LLVM. Keep the atomic instructions and their orders intact.
    file.write_text(llvm19(file.read_text()))
    return file.name


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--verus", type=pathlib.Path)
    cli.add_argument("--compat", action="store_true", help="run only the interpreter controls")
    cli.add_argument("--long", action="store_true", help="explore additional disturbance plans")
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--model", choices=MODELS, action="append",
                     help="default: RC11 for shipped code, both for --compat; shipped IMM needs AArch64 IR")
    transfer = cli.add_mutually_exclusive_group()
    transfer.add_argument("--emit-ir", action="store_true", help="compile on this target without Docker")
    transfer.add_argument("--from-ir", type=pathlib.Path, help="explore IR emitted by --emit-ir on another target")
    cli.add_argument("cases", nargs="*")
    args = cli.parse_args()
    if not (args.compat or args.from_ir or args.verus):
        cli.error("shipped code checks need --verus or --from-ir")
    if args.compat and (args.emit_ir or args.from_ir):
        cli.error("--compat needs no shipped IR")
    if set(args.cases) - set(TESTS):
        cli.error("unknown case")
    out = args.out.resolve()
    out.mkdir(parents=True)
    shutil.copy(HERE / "atomics.c", out)
    base = ["docker", "run", "--rm", "--network=none", "--platform", "linux/amd64",
            "-v", f"{out}:/probe:ro", "-w", "/probe", IMAGE, "timeout", "100s", "genmc"]
    models = args.model or (MODELS if args.compat else ("rc11",))
    if not args.compat and len(models) != 1:
        cli.error("build shipped IR for one model at a time")
    work = []
    for mode in models:
        for name, flag, violation in (("cas-match", "CAS_MATCH", "matching CAS must succeed"),
                                     ("cas-failure-order", "CAS_FAILURE", "publication through failed CAS"),
                                     ("sc-order", "SC_PROBE", "SC store buffering")):
            for wrong in (False, True):
                work.append((f"{mode}: {name}{' wrong' if wrong else ''}", mode, [],
                             [f"-D{flag}", *(["-DWEAKEN"] if wrong else []), "atomics.c"], violation if wrong else ""))
    if not args.compat:
        tree = out / "source"
        if not args.from_ir:
            inputs(tree)
            verus = args.verus.resolve()

        def llvm(case, plan, wrong=False):
            if args.from_ir:
                name = f"{case}-{'wrong' if wrong else plan}.ll"
                shutil.copy(args.from_ir / name, out / name)
            else:
                target = tree
                if wrong:
                    target = out / ("wrong-" + case)
                    inputs(target, MUTANTS.get(case))
                name = build(target, case, plan, wrong, verus, out, models[0])
            if "imm" in models and not re.search(r'^target triple = "aarch64-[^"]*linux-gnu"$',
                                                  (out / name).read_text(), re.M):
                raise SystemExit(f"{name}: shipped IMM expects AArch64 Linux GNU LLVM IR")
            return name

        for case in args.cases or TESTS:
            # The barrier with eight retries timed out under IMM.
            unroll = 4 if case == "barrier" and not args.long else 8
            options = ["-check-liveness", f"-unroll={unroll}"]
            if case == "sem":
                # Diagnose a post that returns without waking a queued waiter,
                # not a post whose weak CAS retries reach the exploration bound.
                options = [f"-unroll={unroll}", "-disable-spin-assume", "-disable-ipr"]
            if case == "once" and models[0] == "imm":
                # Keep the explicit wait diagnostic without nesting it in an inferred spin.
                options += ["-disable-spin-assume"]
            if case == "cond":
                options += ["-disable-function-inliner", "-disable-loop-jump-threading",
                            "-disable-load-annotation", "-disable-assume-propagation"]
            plans = [0, 1, 3, 17, 19, 256] if args.long else [0]
            if case == "cond":
                plans += [20, 21]  # deadline and cancellation while queued
            if args.long and case == "mutex":
                plans += [18, 22]  # EINTR/EAGAIN can follow a wake here
            if case == "sem":
                plans += [512]  # unsupported private ops: actual semaphore fallback
            for plan in plans:
                file = llvm(case, plan)
                for mode in models:
                    work.append((f"{mode}: {case} plan {plan}", mode, options, [file], ""))
            plan = 512 if case == "sem" else 0
            file = llvm(case, plan, True)
            for mode in models:
                why = r"\brace\b" if case in ("lock", "stream", "mutex", "once", "shared") else (
                    {"retire": "waiters.load", "sem": "sem_post left a waiter queued"}.get(case, "Non-terminating spinloop"))
                work.append((f"{mode}: {case} wrong", mode, options, [file], why))

    if args.emit_ir:
        return False
    version = subprocess.check_output([*base, "--version"], text=True).strip()
    print(version, flush=True)
    if not re.search(r"\bGenMC v?0\.20\.0\b", version):
        raise SystemExit("unexpected GenMC version")

    def run(item):
        label, mode, options, program, expected = item
        start = time.monotonic()
        result = subprocess.run([*base, f"-{mode}", "-disable-mm-detector", "-disable-estimation", *options, "--", *program],
                                capture_output=True, text=True, timeout=120)
        log = result.stdout + result.stderr
        complete = re.search(r"Number of complete executions explored:\s+(\d+)", log)
        diagnostic = re.search(r"^Error: .+$", log, re.M)
        if expected:
            passed = (0 < result.returncode < 124 and diagnostic
                      and re.search(expected, log, re.I) and "INTERNAL FAILURE" not in log)
        else:
            passed = (result.returncode == 0 and complete and int(complete[1]) > 0
                      and not diagnostic and "INTERNAL FAILURE" not in log)
        evidence = (diagnostic[0] if passed and expected else expected) or (
            f"{complete[1] if complete else '?'} complete executions")
        print(f"{'ok' if passed else 'FAIL'} {label}: {evidence}; {time.monotonic() - start:.2f}s", flush=True)
        if not passed:
            print(log if len(log) <= 12000 else log[:3500] + "\n...\n" + log[-8000:], flush=True)
        return bool(passed)

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        return sum(pool.map(run, work)) != len(work)


if __name__ == "__main__":
    raise SystemExit(main())
