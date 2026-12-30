//! Threads that still use shared memory although another one may have been told
//! that they are done with it, as in musl's vmlock. A process may unmap a shared
//! barrier as soon as one of its threads returns from it, and other threads may
//! be in there. They count themselves here first, and what ends a mapping waits
//! until nobody is counted. Objects of one process need none of this.
//!
//! Verified for all interleavings (`guests.rs`): only a thread that entered leaves, once, so
//! the count never goes below zero; `wait` returns only after the count was 0, not
//! before anything that the thread had seen; and no thread sleeps there unless somebody is
//! inside or a wakeup is on its way. Trusted are the atomic words, the futex calls, and
//! that the two words are used by this file only (`words`).
use super::{
    alone::Alone,
    proof::{Queue, Share, futex},
    seen::{Comer, Eyes, Present, add_one, latest, read, subtract_one},
};
#[cfg(verus_keep_ghost)]
use super::{
    proof::{
        futex::*,
        history,
        ledger::nothing,
        open_atomic_invariant_in_proof,
        word::{Permission, log, unsigned},
    },
    seen::{calls, came, no_looser, wider},
};
use core::sync::atomic::{
    AtomicU32,
    Ordering::{Relaxed, SeqCst},
};
#[cfg(verus_keep_ghost)]
use guests::*;
use vstd::{invariant::open_atomic_invariant, prelude::*};

#[cfg(verus_keep_ghost)]
#[path = "guests.rs"]
pub mod guests;
#[cfg(verus_keep_ghost)]
#[path = "vm_steps.rs"]
pub mod vm_steps;
/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub mod guests {
    pub struct Count;
    pub struct Empty;
    pub struct Guest;
    pub struct Visitor;
}
#[cfg(not(verus_keep_ghost))]
use guests::*;

/// The threads that are counted, and the threads that wait for them.
static WORDS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// The first values again, for the start of a program and the child of a fork.
///
/// # Safety
/// Nobody who came in before this leaves after it: what a thread was doing in the parent is
/// forgotten.
#[inline(always)]
pub unsafe fn reset(alone: &mut Alone) {
    let _ = alone;
    for word in &WORDS {
        word.store(0, Relaxed);
    }
}

futex::kernel_calls! {
    unsigned, AtomicU32, u32;
    wait(a, op, value, _time) if true => {
        call(a, op, value);
        0
    }
    wake(a: &AtomicU32 => unsigned::id, op, n) if true => { call(a, op, n) }
}

verus! {

/// The names of the one count of this process.
#[inline(always)]
pub uninterp spec fn names() -> Names;

/// The static above, which only this file uses. A fork makes a new count for the
/// child, in which one thread is left that is not inside.
#[verifier::external_body]
#[inline(always)]
fn words() -> (r: (&'static AtomicU32, &'static AtomicU32, Tracked<&'static Count>))
    ensures
        r.2@.constant() == names(), names().inside == unsigned::id(r.0), names().waiting == unsigned::id(r.1),
{
    let [inside, waiting] = &WORDS;
    (inside, waiting, Tracked::assume_new())
}

/// The mappings of this process stay until `leave`. The thread must not wait for
/// one that unmaps before that; it leaves its `Present` here, which `wait` asks for.
/// The eyes are those of the call: this can be in the middle of it.
#[inline(always)]
#[allow(dead_code)] // Some units only wait.
pub fn enter(Tracked(call): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Guest>)
    requires calls(call),
    ensures r@.id() == names().guests, wider(*old(eyes), *final(eyes)), no_looser(*old(eyes), *final(eyes)),
{
    let (inside, _, Tracked(inv)) = words();
    let tracked mut who = call;
    let tracked mut guest = None;
    open_atomic_invariant!(inv => c => {
        proof { on_come(&c, &mut who, inv.constant()); }
        let ghost before = c;
        add_one(inside, Tracked(&mut c.inside), Tracked(eyes));
        proof { guest = Some(on_enter(&mut c, who, inv.constant(), before)); }
    });
    Tracked(guest.tracked_unwrap())
}

#[inline(always)]
#[allow(dead_code)]
pub fn leave(Tracked(guest): Tracked<Guest>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Present>)
    requires guest.id() == names().guests,
    ensures calls(r@), wider(*old(eyes), *final(eyes)), no_looser(*old(eyes), *final(eyes)),
{
    let (inside, waiting, Tracked(inv)) = words();
    let tracked mut left = None;
    let old;
    open_atomic_invariant!(inv => c => {
        proof { on_inside(&c, &guest, inv.constant()); }
        let ghost before = c;
        old = subtract_one(inside, SeqCst, Tracked(&mut c.inside), Tracked(eyes));
        proof { left = Some(on_leave(&mut c, guest, inv.constant(), before)); }
    });
    let tracked (who, share) = left.tracked_unwrap();
    let ghost id = share.id();
    let Tracked(_share) = if old == 1 {
        tell(inside, waiting, Tracked(inv), Tracked(share), Tracked(eyes))
    } else {
        Tracked(share)
    };
    assert(_share.id() == id && _share.has(inv.constant().book, nothing()));
    Tracked(who)
}

/// The last one that left wakes the threads that wait.
#[inline(always)]
fn tell(inside: &AtomicU32, waiting: &AtomicU32, Tracked(inv): Tracked<&'static Count>, Tracked(share): Tracked<Share>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Share>)
    requires
        inv.constant().inside == unsigned::id(inside), inv.constant().waiting == unsigned::id(waiting),
        share.has(inv.constant().book, owing_all()),
    ensures
        r@.id() == share.id(), r@.has(inv.constant().book, nothing()),
        wider(*old(eyes), *final(eyes)), no_looser(*old(eyes), *final(eyes)),
{
    let tracked mut share = share;
    let n;
    // Reading by a change orders this with the announcement of `wait_for` without
    // a total order: if it comes later, the kernel sees the zero.
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        n = latest(waiting, Tracked(&mut c.waiting), Tracked(eyes));
        proof {
            if n == 0 { share = on_nobody(&mut c, share, inv.constant(), before); }
        }
    });
    if n != 0 {
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            kernel_wake(inside, 129, i32::MAX as u32, Tracked(&mut c.queue));
            proof { share = on_wake(&mut c, share, inv.constant(), before); }
        });
    }
    Tracked(share)
}

/// How many are inside, by a write that is not older than what the thread has seen. The
/// evidence is there if it is 0.
#[inline(always)]
fn look(inside: &AtomicU32, Tracked(inv): Tracked<&'static Count>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (u32, Tracked<Option<Empty>>))
    requires inv.constant().inside == unsigned::id(inside),
    ensures
        wider(*old(eyes), *final(eyes)),
        r.0 == 0 ==> r.1@ is Some && r.1@->0.place() >= old(eyes).sees(inv.constant().inside),
{
    let tracked mut empty = None;
    let n;
    open_atomic_invariant!(inv => c => {
        let (value, Ghost(place)) = read(inside, SeqCst, Tracked(&c.inside), Tracked(eyes));
        n = value;
        proof {
            if value == 0 { empty = Some(on_empty(&mut c, inv.constant(), place)); }
        }
    });
    (n, Tracked(empty))
}

/// Returns when no thread is inside that came before the call.
#[inline(always)]
#[allow(dead_code)] // Some units only enter.
pub fn wait(Tracked(comer): Tracked<Comer>) -> (r: Tracked<Empty>)
    requires came(comer),
    ensures r@.place() >= comer.body.eyes.sees(names().inside),
{
    let (inside, _, Tracked(inv)) = words();
    let tracked who = comer.body.call.tracked_unwrap();
    let tracked mut eyes = comer.body.eyes;
    let (n, Tracked(empty)) = look(inside, Tracked(inv), Tracked(&mut eyes));
    if n != 0 {
        return wait_for(Tracked(who), Tracked(eyes));
    }
    Tracked(empty.tracked_unwrap())
}

#[cold]
#[inline]
#[allow(dead_code)]
#[verifier::exec_allows_no_decreases_clause]
fn wait_for(Tracked(who): Tracked<Present>, Tracked(first): Tracked<Eyes>) -> (r: Tracked<Empty>)
    requires calls(who),
    ensures r@.place() >= first.sees(names().inside),
{
    let (inside, waiting, Tracked(inv)) = words();
    let tracked mut who = who;
    let tracked mut eyes = first;
    loop
        invariant
            inv.constant() == names(), names().inside == unsigned::id(inside), names().waiting == unsigned::id(waiting),
            calls(who), wider(first, eyes),
        ensures false,
    {
        let (n, Tracked(empty)) = look(inside, Tracked(inv), Tracked(&mut eyes));
        if n == 0 {
            return Tracked(empty.tracked_unwrap());
        }
        let tracked mut visitor = None;
        open_atomic_invariant!(inv => c => {
            proof { on_come(&c, &mut who, inv.constant()); }
            let ghost before = c;
            add_one(waiting, Tracked(&mut c.waiting), Tracked(&mut eyes));
            proof { visitor = Some(on_count(&mut c, who, inv.constant(), before)); }
        });
        let Tracked(visitor) = rest(inside, n, Tracked(inv), Tracked(visitor.tracked_unwrap()));
        let tracked mut again = None;
        open_atomic_invariant!(inv => c => {
            proof { on_counted(&c, &visitor, inv.constant()); }
            let ghost before = c;
            let _ = subtract_one(waiting, SeqCst, Tracked(&mut c.waiting), Tracked(&mut eyes));
            proof { again = Some(on_go(&mut c, visitor, inv.constant(), before)); }
        });
        proof { who = again.tracked_unwrap(); }
    }
}

/// Sleeps while `n` threads are inside.
#[inline(always)]
#[verifier::loop_isolation(false)]
fn rest(inside: &AtomicU32, n: u32, Tracked(inv): Tracked<&'static Count>, Tracked(visitor): Tracked<Visitor>) -> (r: Tracked<Visitor>)
    requires inv.constant().inside == unsigned::id(inside), n != 0, visitor.id() == inv.constant().visitors,
    ensures r@.id() == inv.constant().visitors,
{
    // An option, and no name for the constant: the verifier fails on others.
    let tracked mut mine = Some(visitor);
    let tracked mut place = Some(ticket());
    let ghost seat = place->0.id();
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let _ = kernel_wait(inside, 128, n, core::ptr::null::<u8>(), Ghost(seat)) atomically loop |update|
        invariant
            place is Some, place->0.id() == seat, mine is Some == !place->0.inside(),
            mine is Some ==> mine->0.id() == inv.constant().visitors,
    {
        let tracked mut more = None;
        open_atomic_invariant!(credit => inv => c => {
            let ghost before = c;
            let tracked next = update((c.inside, c.queue, place.tracked_take()));
            match next {
                Ok((word, queue, end)) => {
                    c.inside = word;
                    c.queue = queue;
                    if !(end@ is Out) { mine = Some(on_rise(&mut c, inv.constant(), before, end@)); }
                }
                Err((word, queue, ticket, another)) => {
                    c.inside = word;
                    c.queue = queue;
                    place = Some(ticket);
                    if place->0.inside() { on_rest(&mut c, mine.tracked_take(), inv.constant(), before) }
                    else { mine = Some(on_rise(&mut c, inv.constant(), before, End::Left)) }
                    more = Some(another);
                }
            }
        });
        match more {
            None => break,
            Some(another) => credit = another,
        }
    };
    Tracked(mine.tracked_unwrap())
}

}

#[inline(always)]
fn call(word: &AtomicU32, operation: usize, value: u32) {
    // SAFETY: the word is static. There is no timeout.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall", inlateout("rax") 202usize => _, in("rdi") word, in("rsi") operation,
            in("rdx") value as usize, in("r10") 0usize, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        core::arch::asm!("svc 0", in("x8") 98usize, inlateout("x0") word => _, in("x1") operation,
            in("x2") value as usize, in("x3") 0usize, options(nostack));
    }
}
