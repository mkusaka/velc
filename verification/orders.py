#!/usr/bin/env python3
"""Run the shipped locks under every order that the memory model allows.

usage: orders.py --verus DIR --out DIR [--jobs N] [TEST ...]

The Verus proofs speak about one word at a time. This check covers what they
leave to an argument: the memory orders between two words, and that an owner
sees what the last one wrote. The sources are those that ship; the only
changes are in `sources` below: loom's atomics, a model of the futex calls and
fewer spins. It is an exhaustive search for the given threads, complete for
most tests with two and with a bound on the preemptions (TESTS) otherwise, and not a proof for any number.
Each wrong version in ROWS for the selected tests must be found out.
"""
import argparse
import concurrent.futures as futures
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
HERE = ROOT / "verification/orders"
# Name with the number of threads: the most preemptions, or None for all orders.
TESTS = {"lock2": None, "lock3": 3, "stream2": None, "stream3": 3, "depth1": None, "mutex2": None, "mutex3": 3, "adapter2": None, "retire2": None, "named2": None, "robust2": None, "shared2": None,
         "shared3": 2, "once2": None, "once3": 2, "cond2": None, "cond3": 3, "quit2": 5, "quit3": 3,
         "timed3": 3, "spin2": None, "spin3": 1, "barrier2": 4, "barrier3": 2, "unmap2": 4, "gone3": 2, "drawer2": None, "drawer3": 3,
         "burst2": None, "burst3": 2, "berth2": None, "berth3": None,
         "list2": None, "list3": 3, "ends2": None, "again_list2": None,
         # The same with signals after which the kernel begins a wait again.
         "again_lock2": None, "again_lock3": 2, "again_stream2": None, "again_mutex2": None, "again_mutex3": 2,
         "again_shared2": None, "again_shared3": 2, "again_once2": None, "again_cond2": None, "again_cond3": 2,
         "again_quit2": 4, "again_timed3": 2, "again_barrier2": 4, "again_barrier3": 2, "again_unmap2": 3}
# File, right, wrong, tests that must fail and the expected first panic.
WRITE = "Causality violation: Concurrent write accesses to `UnsafeCell`."
READ = "Causality violation: Concurrent read and write accesses."
LOAD = "Causality violation: Concurrent load and mut accesses."
DEADLOCK = "deadlock; threads = ["
SYNC, EXTRA = "velc-thread/src/rwlock.rs", "velc-thread_sync_extra/src/standalone.rs"
WAIT = "velc-wait/src/standalone.rs"
ROBUST = "velc-wait/src/robust.rs"
LOCK, STREAM, NORMAL = "velc-lock/src/sleeping.rs", "velc-stdio/src/stream_lock.rs", "velc-wait/src/normal.rs"
COND, GATE = "velc-wait/src/cond.rs", "velc-wait/src/gate.rs"
WORD, VM = "velc-lock/src/word.rs", "velc-lock/src/vm.rs"
LIST, KEYS = "velc-lock/src/threads.rs", "velc-thread/src/keys.rs"
ALLOC, POOL = "velc-alloc/src/allocator.rs", "velc-alloc/src/pool.rs"
ROWS = [
    (LOCK, "FREE, HELD, Ordering::Acquire", "FREE, HELD, Ordering::Relaxed", ["lock2"], WRITE),
    (LOCK, "a, AWAITED, Ordering::Acquire", "a, AWAITED, Ordering::Relaxed", ["lock2"], WRITE),
    (LOCK, "a, FREE, Ordering::Release", "a, FREE, Ordering::Relaxed", ["lock2"], WRITE),
    (STREAM, "a, 0, id, Ordering::Acquire", "a, 0, id, Ordering::Relaxed", ["stream2"], WRITE),
    (STREAM, "a, 0, Ordering::Release", "a, 0, Ordering::Relaxed", ["stream2"], WRITE),
    (STREAM, "if depth==u64::MAX", "if depth==u32::MAX as u64", ["depth1"],
     "recursive FILE lock refused at UINT32_MAX"),
    (NORMAL, "held, 0, want, Acquire", "held, 0, want, Relaxed", ["mutex2"], WRITE),
    (NORMAL, "swap_at(p, Release,", "swap_at(p, Relaxed,", ["mutex2", "adapter2"], WRITE),
    (NORMAL, "if kind != 0 {\n        who = thread();", "if kind != 0 || try_only {\n        who = thread();",
     ["mutex2"], "assertion: model TID not set"),
    (NORMAL, "proof { private_normal(m); }\n        let tracked Held",
     "robust::forget(m);\n        proof { private_normal(m); }\n        let tracked Held",
     ["mutex2"], "assertion: mutex kind has no owner list"),
    (ROBUST, "if kind == 1 {\n        m.recurse.store(0, SeqCst);", "if kind == 2 {\n        m.recurse.store(0, SeqCst);", ["robust2"],
     "assertion `left == right` failed: stale recursion depth"),
    (ROBUST, "compare_exchange(old, new, SeqCst, SeqCst)", "compare_exchange(old, new, Relaxed, Relaxed)", ["robust2"], READ),
    (SYNC, "word, observed, next, Ordering::Acquire", "word, observed, next, Ordering::Relaxed", ["shared2"], READ),
    (SYNC, "word, old, next, Ordering::Release", "word, old, next, Ordering::Relaxed", ["shared2"], READ),
    (EXTRA, "seen::exchange(a, 0, TAKEN, Acquire", "seen::exchange(a, 0, TAKEN, Relaxed", ["spin2"], WRITE),
    (EXTRA, "exchange_weak(a, 0, TAKEN, Acquire", "exchange_weak(a, 0, TAKEN, Relaxed", ["spin2"], WRITE),
    (EXTRA, "write(a, 0, Release", "write(a, 0, Relaxed", ["spin2"], WRITE),
    (EXTRA, "a, new, Release", "a, new, Relaxed", ["once2"], READ),
    (WORD, """recalls_at(*final(receipt), *p, r as int),
                opens_invariants none
                no_unwind
            {
                a.load(Ordering::Acquire)""", """recalls_at(*final(receipt), *p, r as int),
                opens_invariants none
                no_unwind
            {
                a.load(Ordering::Relaxed)""", ["once2"], READ),
    (LIST, "self.word.fetch_or(1, Acquire) & 1", "self.word.fetch_or(1, Relaxed) & 1", ["list2"], WRITE),
    (LIST, "let seen = self.word.fetch_or(1, Acquire);", "let seen = self.word.fetch_or(1, Relaxed);", ["list2"], WRITE),
    (LIST, "self.0.word.fetch_sub(1, Release)", "self.0.word.fetch_sub(1, Relaxed)", ["list2"], WRITE),
    # A thread sleeps and is not in the count.
    (LIST, "self.word.fetch_add(2, Relaxed);", "", ["list2"], DEADLOCK),
    # A handler sets a value for the new use of a key between the two looks.
    (KEYS, " || end.deletions() != before", "", ["ends2"], "assertion: the function of another key"),
    (KEYS, "self.dtor.store(ptr::null_mut(), Relaxed);\n        self.deleted.fetch_add(1, Release);",
     "self.deleted.fetch_add(1, Release);\n        self.dtor.store(ptr::null_mut(), Relaxed);", ["ends2"],
     "assertion: the function of another key"),
    # All three stores of the last thread release, so this test needs all three wrong. Verus refuses each alone.
    (EXTRA, ("&b.leaving, leaving, Release", "&b.entering, leaving, Release", "&b.phase, turned, Release"),
            ("&b.leaving, leaving, Relaxed", "&b.entering, leaving, Relaxed", "&b.phase, turned, Relaxed"), ["barrier2"], READ),
    (ALLOC, "swap(ptr::null_mut(), Ordering::Acquire)", "swap(ptr::null_mut(), Ordering::Relaxed)", ["drawer2", "burst2"], WRITE),
    (ALLOC, "base, Ordering::Release, Ordering::Relaxed", "base, Ordering::Relaxed, Ordering::Relaxed", ["drawer2", "burst2"], WRITE),
    (POOL, "self.0.load(Ordering::Acquire)", "self.0.load(Ordering::Relaxed)", ["berth2"], READ),
    (POOL, "cast_mut(), Ordering::Release)", "cast_mut(), Ordering::Relaxed)", ["berth2"], READ),
    # The last thread ends the barrier although others still use it.
    (EXTRA, "let left = b.leaving.load(Acquire);\n        if left == 0 {",
     "let left = b.leaving.load(Acquire);\n        if left == 0 || op != 0 {", ["barrier2"], "assertion failed: extra::untouched(&b.0)"),
    # A thread returns from a shared barrier and unmaps it before the others are done.
    (EXTRA, "if n == 0 {\n                break;", "if n != 100 {\n                break;", ["unmap2"], "assertion: still used"),
    (EXTRA, "vm::enter(Tracked(call), Tracked(eyes))", "Tracked::<Present>::assume_new()", ["unmap2"], DEADLOCK),
    (VM, "n = latest(waiting, Tracked(&mut c.waiting), Tracked(eyes));", "n = 0;", ["unmap2"], DEADLOCK),
    # The process whose thread owes the wake has unmapped the lock.
    (SYNC, "if wake || more {", "if wake {", ["gone3"], DEADLOCK),
    (GATE, "let order = Acquire;", "let order = Relaxed;", ["timed3"], LOAD),
    (GATE, "let order = Release;", "let order = Relaxed;", ["timed3"], LOAD),
    # A signal does not wait for a thread that gives up, or it is not told.
    (COND, "leaving = true;", "", ["quit2"], DEADLOCK),
    (COND, "if old == 1 {", "if old == 0 {", ["quit2"], DEADLOCK),
    (COND, "kernel_wake(at, 129, 1,", "kernel_wake(at, 129, 0,", ["cond2"], DEADLOCK),
    # A thread that gives up drops the signal that it got.
    (WAIT, "condition_result(!end.gave_up, end.wait, relock", "condition_result(false, end.wait, relock", ["timed3"], DEADLOCK),
    # The new owner can release and retire the mutex before the old owner returns.
    (NORMAL, "let wake = if exit_wakes(unlock_wakes(old), waiting)",
     "if unlock_wakes(old) { super::still_live(p); } let wake = if exit_wakes(unlock_wakes(old), waiting)", ["retire2", "named2"],
     "assertion `left != right` failed: assertion: access after handoff"),
    # The mark alone does not tell about every sleeping thread.
    (NORMAL, "exit_wakes(unlock_wakes(old), waiting)", "unlock_wakes(old)", ["mutex3"], DEADLOCK),
]


SHUTTLE_TESTS = ("lock4", "stream6", "mutex8", "shared6", "once4", "interrupt8", "rounds6", "fork8", "retire2")
SHUTTLE_WRONG = [
    (LOCK, "if old == AWAITED {", "if false && old == AWAITED {", ["lock4"], "deadlock! blocked tasks:"),
    (STREAM, "if wake_needed(old) {", "if false && wake_needed(old) {", ["stream6"], "deadlock! blocked tasks:"),
    (NORMAL, "exit_wakes(unlock_wakes(old), waiting)", "false", ["mutex8"], "assertion: mutex release lost its wake"),
    (SYNC, "if wake || more {", "if false && (wake || more) {", ["shared6"], "deadlock! blocked tasks:"),
    (EXTRA, "if once_notify(old) {", "if false && once_notify(old) {", ["once4"], "deadlock! blocked tasks:"),
    (WAIT, "condition_result(!end.gave_up, end.wait, relock", "condition_result(!end.gave_up, 0, relock", ["interrupt8"],
     "assertion: lost condition error"),
    (WAIT, "let relock = mutex_lock(unsafe { &*m }, false, ptr::null(), comer);", "let relock = 0;", ["interrupt8"],
     "assertion: condition returned without its mutex"),
    (EXTRA, "rouse(name_of(&b.phase), barrier_wake(op));", "let _ = op;", ["rounds6"], "deadlock! blocked tasks:"),
    (LOCK, "self.release(Key(Tracked::assume_new()));", "", ["fork8"], "assertion: child lock was not reopened"),
    next(row for row in ROWS if "retire2" in row[3]),
]


def replace(text, *changes):
    for right, wrong in changes:
        if text.count(right) != 1:
            raise SystemExit(f"stale change: {right!r} occurs {text.count(right)} times")
        text = text.replace(right, wrong)
    return text


def function(text, name):
    start = re.search(rf"^fn {name}[(<]", text, re.M).start()
    return text[start:re.compile(r"^(\S.*)?\}\n", re.M).search(text, start).end()]


def functions(text, names):
    """Functions with and without contracts, in the macro that removes these."""
    text = re.sub(r'(?:pub )?(?:unsafe (?:extern "C" )?|extern "C" )fn ', 'fn ', text)
    return "verus! {\n" + "".join(function(text, n) for n in names.split()) + "}\n"


def calls(text):
    """The futex calls of a component, which macros make."""
    start = text.index("kernel_calls! {")
    return text[start:text.index("}\n", text.rindex("parking! {")) + 2]


def block(text, start):
    """An item of several lines."""
    start = text.index(start)
    return text[start:text.index("\n}\n", start) + 3]


def structure(text, name):
    start = text.index(f"struct {name} {{")
    return "pub " + text[start:text.index("\n}\n", start) + 3]


def place(text, name):
    """A struct of one atomic word and its functions."""
    start = text.index(f"struct {name}(")
    return text[start:text.index("\n}\n", text.index(f"impl {name} {{", start)) + 3].replace("const fn", "fn").replace("    fn ", "    pub fn ")


def sources(tree, row=None):
    """The files of src/velc, made from the shipped sources."""
    def read(name):
        text = (ROOT / "crates" / name).read_text()
        if row and row[0] == name:
            text = replace(text, *([row[1:3]] if isinstance(row[1], str) else zip(row[1], row[2])))
        return text.replace("core::sync::atomic", "loom::sync::atomic")
    tree.mkdir(parents=True)

    def emit(name, text):
        (tree / f"{name}.rs").write_text(text.replace("loom::", "crate::backend::"))

    for name in ("proof", "word", "view", "futex", "pocket"):
        # Several modules have a copy, and a crate exports a macro once.
        text = re.sub(r"^#\[macro_export\]\n", "", read(f"velc-lock/src/{name}.rs"), flags=re.M)
        emit(name, re.sub(r"^pub use (\w+;|futex::\{crowd_parking)", r"pub(crate) use \1", text, flags=re.M))
    pause = ("core::hint::spin_loop();", "loom::thread::yield_now();")
    lock = read(LOCK)
    lock = replace(lock[:lock.index("// Plain `inline`")], pause, ("SPINS: u32 = 100", "SPINS: u32 = 1"),
                   ("const fn new", "fn new"), ("const fn with_storage", "fn with_storage"))
    emit("lock", "\n".join(l for l in lock.splitlines() if not l.startswith("//!")) + """
fn futex(a: &AtomicI32, _: usize, value: i32) { crate::kernel::wait_signed(a, value); }
fn wake(a: *const AtomicI32) { crate::kernel::wake(a.addr(), 1); }
pub fn new() -> Lock { Lock::new() }
#[cfg(feature = "shuttle")]
pub fn fork_copy(a: &Lock) -> Lock { Lock(AtomicI32::new(a.0.load(Ordering::Relaxed)), Ghost::assume_new()) }
pub fn with(a: &Lock, _: u32, inside: &dyn Fn()) {
    let key = a.acquire();
    inside();
    a.release(key);
}
""")
    vm = read(VM)
    vm = vm[:vm.index("#[inline(always)]\nfn call(")]
    emit("vm", vm.replace(vm[vm.index("static WORDS"):vm.index("futex::kernel_calls!")], """loom::lazy_static! {
    static ref WORDS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
}
""").replace("] = &WORDS;", "] = &*WORDS;").replace("    alone::Alone,\n", "").replace("    Ordering::{Relaxed, SeqCst},\n", "    Ordering::SeqCst,\n") + """
fn call(word: &AtomicU32, operation: usize, value: u32) {
    if operation == 129 { crate::kernel::wake(core::ptr::from_ref(word).addr(), value as usize) } else { crate::kernel::wait(word, value); }
}
""")
    stream = read(STREAM)
    increment = re.search(r"(?ms)^    fn increment\(.*?^    \}\n", stream)[0]
    stream = replace(stream[:stream.index("use velc_lock::threads")], ("use velc_lock::proof::{word::unsigned, *};", '#[path = "proof.rs"]\nmod proof;\nuse proof::{word::unsigned, *};'))
    emit("stream", stream + "impl Lock {\n" + increment + "}\n" + """
fn futex(a: &AtomicU32, operation: i32, value: u32) {
    if operation == 128 { crate::kernel::wait(a, value); } else { crate::kernel::wake(a as *const AtomicU32 as usize, 1) }
}
pub fn new() -> Lock { Lock { owner: AtomicU32::new(0), depth: Default::default() } }
pub fn old_depth(a: &Lock) {
    a.owner.store(1, Ordering::Relaxed);
    a.depth.store(u32::MAX.into(), Ordering::Relaxed);
    assert!(a.increment(), "recursive FILE lock refused at UINT32_MAX");
    assert_eq!(u64::from(a.depth.load(Ordering::Relaxed)), u64::from(u32::MAX) + 1);
}
pub fn with(a: &Lock, id: u32, inside: &dyn Fn()) {
    a.own(id, 0);
    inside();
    a.free(live_marked(&a.owner), Tracked::assume_new());
}
""")
    unit = read(WAIT)
    robust = read(ROBUST)
    # The handoff uses the shipped owner exchange, claim and depth reset, not the list or the kernel.
    give = re.search(r"m\.held\.swap\(DIED, \w+\)", robust)[0]
    take = re.search(r"m\.held\.compare_exchange\(old, new, \w+, \w+\)", robust)[0]
    normal = replace(read(NORMAL), ("held.as_ptr().expose_provenance()", "core::ptr::from_ref(held).addr()"))
    emit("normal", normal)
    emit("seen", read("velc-lock/src/seen.rs"))
    emit("queue", read("velc-wait/src/queue.rs"))
    emit("gate", replace(read(GATE), ("a.as_ptr().expose_provenance()", "core::ptr::from_ref(a).addr()")))
    # The atomics of loom are larger.
    cond = replace(read(COND), ("wrapping_add(24)", "wrapping_add(offset_of!(Waiter, ready))"),
                   ("wrapping_add(28)", "wrapping_add(offset_of!(Waiter, state))"))
    emit("cond", re.sub(r"(?m)^const _: \(\) = assert!\(\n[^;]*offset_of[^;]*;\n", "", cond))
    emit("owner", read("velc-wait/src/owner.rs"))
    emit("wait", """use loom::sync::atomic::AtomicU32;
use vstd::prelude::*;
#[path = "proof.rs"]
mod proof;
#[path = "normal.rs"]
mod normal;
#[path = "seen.rs"]
mod seen;
#[path = "queue.rs"]
mod queue;
#[path = "owner.rs"]
mod owner;
mod robust {
    // The per-thread list is outside the model; ownership and depth are not.
    pub fn forget(m: &super::Mutex) {
        assert!(matches!(m.kind & !128, 1 | 2), "assertion: mutex kind has no owner list");
    }
}
#[path = "gate.rs"]
mod gate;
#[path = "cond.rs"]
mod cond;
use cond::Until;
use queue::{Links, Root};
use seen::{Body, Comer};
use core::ptr;
use loom::sync::atomic::Ordering::*;
pub struct Timespec;
const SPINS: u32 = 1;
const WAITING: u32 = 0;
const SHUT: u32 = 1;
const SIGNALED: u32 = 1;
const LEAVING: u32 = 2;
""" + ("verus! {\n" + block(unit, "trait Turns: ") + "}\n" + functions(unit, "mark exit_wakes unlock_wakes futex_op futex_wait_op owned claim_word mutex_type recurse_update recurse_release wait_retry lock_handoff enter"
                " condition_result mutex_kind checked_kind unlock_answer unlock_any mutex_unlock")
        + "".join(structure(unit, n) for n in ("Cond", "Waiter"))
        + functions(unit, "private_cond_wait signal")).replace(".as_ptr().expose_provenance()", ".at()") + """
trait At { fn at(&self) -> usize; }
impl At for AtomicU32 { fn at(&self) -> usize { ptr::from_ref(self).addr() } }
/// A mutex and a condition. The memory of the condition ends with `destroy`.
pub struct Mutex { kind: u32, held: AtomicU32, waiters: AtomicU32, recurse: AtomicU32 }
fn new_mutex() -> Mutex { Mutex { kind: 0, held: AtomicU32::new(0), waiters: AtomicU32::new(0), recurse: AtomicU32::new(0) } }
loom::thread_local! { static TID: core::cell::Cell<u32> = core::cell::Cell::new(0); }
fn tid() -> u32 {
    let id = TID.with(|t| t.get());
    assert!(id != 0, "assertion: model TID not set");
    id
}
fn mutex_lock(m: &Mutex, try_only: bool, ts: *const Timespec, comer: Tracked<Comer>) -> i32 { normal::lock(m, m.kind & 3, try_only, ts, comer).0 }
fn unlock_special(_: &Mutex, _: Tracked<&mut Body>) -> i32 { unreachable!("only for other kinds") }
fn wait_point(a: &AtomicU32, value: u32, ts: *const Timespec, _: u32, _: bool) -> i32 {
    crate::kernel::wait_condition(a, value, !ts.is_null())
}
pub struct Pair(Mutex, Cond);
impl Pair {
    pub fn new() -> Self {
        let zero = || AtomicU32::new(0);
        Self(new_mutex(), Cond { shared: 0, seq: zero(), waiters: zero(), clock: 0, gate: zero(),
            head: Root::new(), reserved: 0, tail: Root::new() })
    }
    #[cfg(feature = "shuttle")]
    pub fn new_checked() -> Self {
        let mut p = Self::new();
        p.0.kind = 2;
        p
    }
    #[cfg(feature = "shuttle")]
    pub fn set_thread(id: u32) { TID.with(|slot| slot.set(id)); }
    #[cfg(feature = "shuttle")]
    pub fn assert_owned(&self) {
        assert!(owned(self.0.held.load(Relaxed), tid()), "assertion: condition returned without its mutex");
    }
    pub fn lock(&self) { assert_eq!(mutex_lock(&self.0, false, ptr::null(), unsafe { seen::comer() }), 0); }
    pub fn unlock(&self) { release(&self.0); }
    /// The deadline passes if the kernel says so. True: it did.
    pub fn wait(&self, timed: bool) -> bool {
        match self.wait_result(timed) { 0 => false, 110 if timed => true, e => panic!("assertion: {e}") }
    }
    pub fn wait_result(&self, timed: bool) -> i32 {
        let ts = if timed { ptr::dangling() } else { ptr::null() };
        private_cond_wait(&self.1, ptr::from_ref(&self.0).cast_mut(), ts, Tracked::assume_new(), unsafe { seen::comer() })
    }
    pub fn signal(&self, all: bool) { assert_eq!(signal(&self.1, all, unsafe { seen::comer() }), 0); }
    /// Who uses the condition now waits for ever.
    pub fn destroy(&self) { self.1.gate.store(1, Relaxed); }
}
fn pause() { loom::thread::yield_now(); }
fn wait_word(a: &AtomicU32, value: u32, _: *const Timespec, _: u32, _: bool) -> i32 { crate::kernel::wait(a, value) }
fn wake_at(address: usize, count: u32, _: bool) { crate::kernel::wake(address, count as usize) }
pub fn new() -> Mutex { new_mutex() }
/// Only the first owner has the waiter mark. The second can retire the object before the wake.
pub fn taken() -> Mutex { Mutex { held: AtomicU32::new(mark(claim_word(0, 0))), ..new_mutex() } }
fn release(m: &Mutex) {
    assert_eq!(normal::unlock_entry(ptr::from_ref(m).cast_mut(), Tracked::assume_new(), Tracked::assume_new(), Tracked::assume_new()), 0);
}
pub fn retire(m: &Mutex, id: u32) {
    if id == 2 { assert_eq!(mutex_lock(m, false, ptr::null(), unsafe { seen::comer() }), 0); }
    release(m);
    if id == 2 { m.waiters.store(u32::MAX, SeqCst); }
}
pub fn recursive() -> Mutex {
    Mutex { kind: 1, held: AtomicU32::new(mark(claim_word(1, 1))), recurse: AtomicU32::new(1), ..new_mutex() }
}
pub fn named(m: &Mutex, id: u32) {
    TID.with(|t| t.set(id));
    if id == 1 {
        release(m);
        assert!(owned(m.held.load(Relaxed), id));
    } else {
        assert_eq!(normal::unlock_entry(ptr::from_ref(m).cast_mut(), Tracked::assume_new(), Tracked::assume_new(), Tracked::assume_new()), 1);
    }
    retire(m, id);
}
fn still_live(late: *const Mutex) {
    // The model retains the allocation but poisons the count on retirement.
    loom::thread::yield_now();
    assert_ne!(unsafe { (*late).waiters.load(SeqCst) }, u32::MAX, "assertion: access after handoff");
}
""" + functions(robust, "claim reset_depth") + """
pub fn listed(kind: u32) -> Mutex {
    Mutex { kind: kind | 4, held: AtomicU32::new(1), ..new_mutex() }
}
pub fn owner_death(m: &Mutex, id: u32, inside: &dyn Fn()) {
    const DIED: u32 = 0x40000000;
    let kind = m.kind & 3;
    if id == 1 {
        inside();
        if kind == 1 { m.recurse.store(2, SeqCst); }
        assert_eq!(""" + give + """, 1);
    } else {
        let old = DIED;
        let new = claim(old, id, false);
        if """ + take + """.is_ok() {
            reset_depth(m, kind);
            assert_eq!(m.recurse.load(SeqCst), 0, "stale recursion depth");
            inside();
        }
    }
}
/// The condition adapter uses the same releasing exchange as the C entry.
pub fn adapter(m: &Mutex, inside: &dyn Fn()) {
    assert_eq!(mutex_lock(m, false, ptr::null(), unsafe { seen::comer() }), 0);
    inside();
    assert_eq!(mutex_unlock(ptr::from_ref(m).cast_mut(), Tracked::assume_new(), Tracked::assume_new()), 0);
}
/// The second thread tries before it waits.
pub fn with(m: &Mutex, id: u32, inside: &dyn Fn()) {
    if id != 2 || mutex_lock(m, true, ptr::null(), unsafe { seen::comer() }) != 0 { assert_eq!(mutex_lock(m, false, ptr::null(), unsafe { seen::comer() }), 0); }
    inside();
    release(m);
}
""")
    unit = read(SYNC)
    emit("state", read("velc-thread/src/rwlock/state.rs"))
    emit("sync", """use core::ptr;
use loom::sync::atomic::{AtomicU32, Ordering};
use vstd::{invariant::open_atomic_invariant, prelude::*};
#[path = "proof.rs"]
mod proof;
#[path = "state.rs"]
mod state;
use proof::{word::unsigned, *};
pub struct Deadline { sec: i64, nsec: i64 }
""" + replace(calls(unit) + "#[allow(dead_code)]\n" + structure(unit, "RwLock")
              + functions(unit, "live address deadline_of expired count_waiter pause enter tell leave take unlock rwlock_unlock"),
              pause, ("spins < 32", "spins < 1")) + """
fn futex(a: *const AtomicU32, operation: usize, value: u32, _: *const Deadline) -> isize {
    if operation & 127 == 1 { crate::kernel::wake(a.addr(), value as usize); return 0; }
    // SAFETY: a waiter names a live word.
    -crate::kernel::wait(unsafe { &*a }, value) as isize
}
pub fn new(shared: u32) -> RwLock { RwLock { word: AtomicU32::new(0), waiters: AtomicU32::new(0), shared, reserved: [0; 11] } }
pub fn lock(a: &RwLock, writer: bool) { assert_eq!(take((&raw const *a).cast_mut(), writer, true, ptr::null()), 0); }
pub fn release(a: &RwLock) { assert_eq!(rwlock_unlock((&raw const *a).cast_mut()), 0); }
""")
    unit = read(EXTRA)
    emit("extra", """use loom::sync::atomic::{AtomicU32, Ordering::*};
use vstd::{invariant::open_atomic_invariant, prelude::*};
#[path = "proof.rs"]
mod proof;
use proof::{word::unsigned, *};
#[path = "vm.rs"]
mod vm;
#[path = "seen.rs"]
mod seen;
use seen::{Body, Comer, Eyes, Present, read, subtract_one, write};
""" + block(unit, "mod ghosts {") + """use ghosts::*;
const TAKEN: u32 = 16;
""" + calls(unit) + replace(functions(unit, "spin_wait spin_give_back spin_try told_spin live_spin pthread_spin_lock pthread_spin_trylock"
                                         " pthread_spin_unlock relax"), pause)
        + functions(unit, "once_state once_restore once_notify live_once look begin_once wake_waiters leave_once end_once"
                " gate_handoff gate_waiting barrier_wake barrier_route registered told next_phase"
                " last_leaver park_gate enter unpark give_back gate_lock gate_unlock live_barrier doze rouse name_of"
                " count_left current register await_turn depart meet")
          .replace("a: *const u32,", "a: *const AtomicU32,")
          .replace("-> *const u32", "-> *const AtomicU32")
          .replace("(r: *const u32)", "(r: *const AtomicU32)").replace("a.as_ptr()", "a")
        + structure(unit, "Barrier")
        + functions(unit, "pthread_barrier_wait pthread_barrier_destroy") + """
fn futex(a: &AtomicU32, operation: usize, value: u32) { futex_addr(a, operation, value) }
fn futex_addr(a: *const AtomicU32, operation: usize, value: u32) {
    // SAFETY: a waiter names a live word.
    if operation & 127 == 1 { crate::kernel::wake(a.addr(), value as usize) } else { crate::kernel::wait(unsafe { &*a }, value); }
}
pub fn new_once() -> AtomicU32 { AtomicU32::new(0) }
pub fn once(a: &AtomicU32, init: impl Fn() -> bool) {
    let ghost = || live_once((&raw const *a).cast_mut()).1;
    if once_state(look(a, ghost()).0).0 { return; }
    let (chosen, share, _) = begin_once(a, ghost(), arrive_in_crowd(ghost()));
    if chosen { end_once(a, init(), ghost(), share); }
}
/// The second thread tries before it waits.
pub fn spin(a: &AtomicU32, id: u32, inside: &dyn Fn()) {
    let p = (&raw const *a).cast_mut();
    if id != 2 || pthread_spin_trylock(p) != 0 { pthread_spin_lock(p); }
    inside();
    pthread_spin_unlock(a, live_spin(p).1, Tracked::assume_new(), unsafe { seen::comer() });
}
pub fn new_barrier(threads: u32, shared: bool) -> Barrier {
    let zero = || AtomicU32::new(0);
    Barrier { gate: zero(), phase: zero(), limit_minus_one: threads - 1 | (shared as u32) << 31, arrived: zero(), leaving: zero(), entering: zero(), reserved: [0; 2] }
}
pub fn join(b: &Barrier) -> bool { pthread_barrier_wait((&raw const *b).cast_mut()) == -1 }
/// Other data is in the memory afterwards. `untouched` says whether it stays.
pub fn destroy(b: &Barrier) {
    assert_eq!(pthread_barrier_destroy((&raw const *b).cast_mut()), 0);
    b.phase.store(0, Relaxed);
    b.leaving.store(100, Relaxed);
}
/// The same after `munmap`, by any thread.
pub fn unmap(b: &Barrier) {
    vm::wait(unsafe { seen::comer() });
    b.phase.store(0, Relaxed);
    b.entering.store(100, Relaxed);
    let left = b.leaving.swap(100, AcqRel);
    assert!(left == 0 || left == 100, "assertion: still used");
}
pub fn untouched(b: &Barrier) -> bool { b.leaving.load(Relaxed) == 100 }
""")
    unit = read(LIST)
    emit("list", """use core::marker::PhantomData;
use loom::sync::atomic::{AtomicU32, Ordering::*};
pub struct List { word: AtomicU32 }
pub struct Held<'a>(&'a List, PhantomData<*mut ()>);
fn mask(_: u64) {}
fn call(_: usize, [at, operation, value, ..]: [usize; 6]) {
    // SAFETY: a waiter names a live word.
    if operation == 129 { crate::kernel::wake(at, value) } else { crate::kernel::wait(unsafe { &*core::ptr::with_exposed_provenance::<AtomicU32>(at) }, value as u32); }
}
impl List {
""" + (re.search(r"(?ms)^    pub fn lock\(.*?^    \}\n", unit)[0].replace("'static", "'_") + "}\n"
       + block(unit, "impl Drop for Held")).replace(".as_ptr().expose_provenance()", ".at()") + """
trait At { fn at(&self) -> usize; }
impl At for AtomicU32 { fn at(&self) -> usize { core::ptr::from_ref(self).expose_provenance() } }
pub fn new() -> List { List { word: AtomicU32::new(0) } }
pub fn with(a: &List, inside: &dyn Fn()) {
    let held = a.lock();
    inside();
    drop(held);
}
""")
    unit = read(KEYS)
    # A slot of one thread and its key. The handler comes where the shipped function reads the table.
    emit("ends", """use core::ptr;
use loom::sync::atomic::{AtomicPtr, AtomicU32, Ordering::*};
use vstd::prelude::*;
pub struct Key { slot: AtomicPtr<u8>, end: End, made: AtomicU32 }
fn place(k: &Key) -> Place<'_> { Place(&k.slot) }
fn end(k: &Key) -> &End { &k.end }
fn handler(k: &Key) { if k.made.load(Acquire) == 1 { k.slot.store(ptr::without_provenance_mut(0x21), Relaxed); } }
verus! {
#[verifier::external_body]
struct Place<'a>(&'a AtomicPtr<u8>);
""" + block(unit, "impl Place {").replace("impl Place", "impl Place<'_>")
      + block(unit, "struct End {")[:block(unit, "struct End {").index("\n") + 1] + block(unit, "impl End {")
      + replace(function(unit, "take"), ("i: usize", "i: &Key"), ("    requires i < 128,\n", ""),
                ("    let dtor = end.function();", "    handler(i);\n    let dtor = end.function();\n    handler(i);")) + """}
pub fn new() -> Key {
    let end = End { dtor: AtomicPtr::new(ptr::without_provenance_mut(0x10)), deleted: AtomicU32::new(0) };
    Key { slot: AtomicPtr::new(ptr::without_provenance_mut(0x11)), end, made: AtomicU32::new(0) }
}
/// One thread ends. The other one, which has the lock, deletes the key and makes it again.
pub fn leave(k: &Key, id: u32) {
    if id != 1 {
        k.slot.store(ptr::null_mut(), Relaxed);
        k.end.close();
        k.end.open(ptr::without_provenance_mut(0x20));
        k.made.store(1, Release);
    } else if let Some((dtor, value)) = take(k) {
        assert!(dtor.addr() + 1 == value.addr(), "assertion: the function of another key");
    }
}
""")
    emit("alloc", """use core::ptr;
use loom::sync::atomic::{AtomicPtr, Ordering};
use vstd::prelude::*;
/// The right to a mapping has no value at run time.
pub struct Mapping;
pub struct Class(pub loom::cell::UnsafeCell<u32>);
verus! {
""" + "pub " + place(read(ALLOC), "Drawer") + "pub " + place(read(POOL), "Berth") + """}
pub fn new_drawer() -> Drawer { Drawer::empty(Ghost::assume_new()) }
pub fn new_berth() -> Berth { Berth(AtomicPtr::new(ptr::null_mut())) }
pub fn take(d: &Drawer) -> *mut u8 { d.take().0 }
pub fn put(d: &Drawer, p: *mut u8) -> bool { d.put(p, Tracked::assume_new()).is_ok() }
""")


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--verus", required=True, type=pathlib.Path)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--shuttle", action="store_true", help="sample SC schedules instead of running Loom")
    cli.add_argument("--iterations", type=int, default=100, help="Shuttle executions per test and scheduler")
    cli.add_argument("--seed", type=int, default=314159, help="Shuttle random and PCT seed")
    cli.add_argument("tests", nargs="*")
    args = cli.parse_args()
    out, verus = args.out.resolve(), args.verus.resolve()
    out.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "RUSTFLAGS": f"--cfg loom --extern vstd={verus}/libvstd.rlib -L dependency={verus}",
           "CARGO_TARGET_DIR": str(out / "target"), "CARGO_BUILD_JOBS": str(args.jobs)}

    def build(name, row=None):
        tree = out / name
        shutil.rmtree(tree, ignore_errors=True)
        shutil.copytree(HERE, tree)
        shutil.copy(ROOT / "rust-toolchain.toml", tree)
        sources(tree / "src/velc", row)
        feature = ["--no-default-features", "--features", "shuttle"] if args.shuttle else []
        run = subprocess.run(["cargo", "build", "--release", "--locked", "--quiet", *feature], cwd=tree, env=env, text=True, capture_output=True)
        if run.returncode:
            raise SystemExit(f"{name} does not compile:\n{run.stderr[-4000:]}")
        shutil.copy(out / "target/release/velc-orders", tree / "check")
        return tree / "check"

    def check(program, test, wrong):
        bound = [] if TESTS[test] is None else [str(TESTS[test])]
        run = subprocess.run([program, test, *bound], text=True, capture_output=True)
        status = f"exit {run.returncode}: {run.stderr[:1500]}"
        if wrong is None:
            return test, None if run.returncode == 0 else status
        # Loom may abort during unwinding. A secondary panic is not evidence.
        expected = wrong[4]
        header = re.search(r"(?m)^thread .* panicked at .*:$", run.stderr)
        # LOOM_LOCATION prefixes the diagnostic with a blank line.
        message = run.stderr[header.end():].lstrip("\n").partition("\n")[0] if header else ""
        found = message.startswith(DEADLOCK) if expected == DEADLOCK else message == expected
        rejected = run.returncode in (101, -signal.SIGABRT) and found
        return f"{test}: {wrong[1]!r} -> {wrong[2]!r}", None if rejected else f"expected {expected}; {status}"

    if args.shuttle:
        tests = args.tests or SHUTTLE_TESTS
        if set(tests) - set(SHUTTLE_TESTS) or args.iterations <= 0:
            cli.error("unknown Shuttle test or nonpositive iteration count")
        good = build("shuttle")
        todo = [(good, test, schedule, None) for test in tests for schedule in ("pct", "random")]
        for i, wrong in enumerate(SHUTTLE_WRONG):
            if wrong[3][0] in tests:
                bad = build(f"shuttle-wrong{i}", wrong)
                todo += [(bad, wrong[3][0], schedule, wrong[4]) for schedule in ("pct", "random")]

        def shuttle(item):
            program, test, schedule, want = item
            command = [program, test, schedule, str(args.iterations), str(args.seed)]
            result = subprocess.run(command, cwd=program.parent, capture_output=True, text=True, timeout=120)
            observed = re.search(r"(?m)^thread .* panicked at .*:\n([^\n]+)", result.stderr)
            found = observed and observed[1].startswith(want) if want else False
            good = result.returncode == 101 and found if want else result.returncode == 0 and result.stdout.strip() == f"{args.iterations} executions"
            print(f"{'ok' if good else 'FAIL'} {test} {schedule}: " + (f"control: {want}" if want else result.stdout.strip()), flush=True)
            if not good:
                print(f"exit {result.returncode}\n{result.stdout}\n{result.stderr[:2000]}\n{result.stderr[-2000:]}", flush=True)
            return bool(good)

        with futures.ThreadPoolExecutor(args.jobs) as pool:
            failures = len(todo) - sum(pool.map(shuttle, todo))
        print(f"{len(tests)} Shuttle tests, {len(todo) - 2 * len(tests)} controls, {failures} failed; seed {args.seed}")
        return bool(failures)

    tests = args.tests or list(TESTS)
    if unknown := set(tests) - TESTS.keys():
        cli.error(f"unknown tests: {sorted(unknown)}")
    good = build("shipped")
    todo = [(good, t, None) for t in tests]
    for i, row in enumerate(ROWS):
        if selected := [t for t in row[3] if t in tests]:
            wrong = build(f"wrong{i}", row)
            todo.extend((wrong, t, row) for t in selected)
    bad = 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        for what, problem in pool.map(lambda t: check(*t), todo):
            bad += bool(problem)
            if problem:
                print(f"FAIL {what}: {problem}")
    print(f"{len(tests)} tests, {len(todo) - len(tests)} wrong versions, {bad} failed")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
