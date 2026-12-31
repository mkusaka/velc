//! What the kernel does for threads that sleep on a word, as contracts.
//!
//! The kernel has a line of sleeping threads for each word. Only a trusted futex
//! call can change it, and every change is a step of the caller's model, because
//! the line is in the invariant of the object. `kernel_calls` makes the two
//! trusted functions for one kind of word; the component gives the system call.
//! The semaphore uses the `Line` only.
#![allow(unused_macros, unused_imports)]
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Queue;

#[cfg(verus_keep_ghost)]
verus! {

/// The threads in the kernel that wait at one word, and those that were
/// woken and did not return yet.
pub ghost struct Line {
    pub at: int,
    /// The bit of the operation that says who shares the word. Private and
    /// shared operations do not see each other.
    pub flag: u32,
    pub asleep: nat,
    pub woken: nat,
}

/// The kernel's side of a futex word. Only trusted calls make or change it.
#[verifier::external_body]
pub tracked struct Queue {}

impl Queue {
    #[inline(always)]
    pub uninterp spec fn view(&self) -> Line;
}

/// Whether the kernel knows private futexes. Every Linux since 2.6.22 does.
#[inline(always)]
pub uninterp spec fn has_private() -> bool;

/// Whether the operations with this flag do anything. Otherwise the kernel
/// answers ENOSYS.
#[inline(always)]
pub open spec fn understood(flag: u32) -> bool { flag == 0 || has_private() }

/// A wakeup for up to `n` threads takes them out of the line.
#[inline(always)]
pub open spec fn woke(a: Line, b: Line, n: u32) -> bool {
    let w = if a.asleep <= n { a.asleep } else { n as nat };
    b == Line { asleep: (a.asleep - w) as nat, woken: a.woken + w, ..a }
}

/// How a call that may have slept ends.
pub ghost enum End {
    /// It was not in the line, or not any more.
    Out,
    /// It left the line by itself.
    Left,
    /// A wakeup took it out of the line.
    Woken,
}

#[inline(always)]
pub open spec fn ended(a: Line, b: Line, end: End) -> bool {
    match end {
        End::Out => b == a,
        End::Left => a.asleep > 0 && b == Line { asleep: (a.asleep - 1) as nat, ..a },
        End::Woken => a.woken > 0 && b == Line { woken: (a.woken - 1) as nat, ..a },
    }
}

/// The kernel compared the word and put the thread in the line.
#[inline(always)]
pub open spec fn enters(a: Line, b: Line, value: int, seen: int) -> bool {
    value == seen && understood(a.flag) && b == Line { asleep: a.asleep + 1, ..a }
}

/// A signal took the thread out of the line, and its call goes on.
#[inline(always)]
pub open spec fn leaves(a: Line, b: Line) -> bool { ended(a, b, End::Left) }

/// Whether a call of a thread has it in the line now.
pub tracked struct Ticket {
    ghost inside: bool,
    ghost id: int,
}

impl Ticket {
    /// Another ticket cannot be shown to have the same one.
    #[inline(always)]
    pub closed spec fn id(self) -> int { self.id }
    #[inline(always)]
    pub closed spec fn inside(self) -> bool { self.inside }
}

#[inline(always)]
pub proof fn ticket() -> (tracked out: Ticket)
    ensures !out.inside(),
{
    Ticket { inside: false, id: arbitrary() }
}

/// The word that has this address, for calls after its memory is gone.
#[inline(always)]
pub uninterp spec fn word_at(address: usize) -> int;

}

/// `kernel_wait` is FUTEX_WAIT, which sleeps while the word has the value.
/// The kernel compares the word and adds the thread to its line in one step, if it does
/// so at all. A signal may take the thread out again before a wakeup does: if its
/// handler was set with SA_RESTART, or there is none, the same call begins once more,
/// compares the word again, and may add the thread again. These steps, any number of
/// them, are the `Err`: `enters` and `leaves` in turn. At the end (`Ok`) the thread leaves
/// the line if it is there. A wakeup always ends the call. The result is an error or
/// 0; only 0, EINTR and EAGAIN may follow a wakeup.
///
/// A zero wait is allowed only for an explicit caller whose word has no delayed
/// writes. An acquire-only exchange can otherwise leave a zero visible to the
/// kernel even after the exchange (`ready` in `seen.rs`). The function is generic
/// so that no erased part of its contract gets into the object.
///
/// `kernel_wake` is FUTEX_WAKE. The kernel uses the address as a name only: the
/// memory may be gone already. There are never more threads than `n` can count.
///
/// A component whose system call does not take every operation says after `if` which
/// ones it takes.
///
/// The ordinary compiler gets a function without the contract, because the macro
/// `verus` cannot erase `atomically`. Both objects must be equal, so the two
/// cannot differ in what they do.
#[macro_export]
macro_rules! kernel_calls {
    ($module:ident, $atomic:ident, $value:ident;
     wait($a:ident, $op:ident, $seen:ident, $time:ident) if $can:expr $(, allow_zero = $zero:literal)? => $wait:block
     wake($at:ident: $place:ty => $id:path, $act:ident, $n:ident) if $given:expr => $wake:block) => {
        #[cfg(not(verus_keep_ghost))]
        #[inline(always)]
        fn kernel_wait<T>($a: &$atomic, $op: usize, $seen: $value, $time: *const T, _ticket: Ghost<int>, _step: Tracked<()>)
            -> i32 $wait

        #[cfg(verus_keep_ghost)]
        verus! {
        #[verifier::external_body]
        #[inline(always)]
        fn kernel_wait<T>($a: &$atomic, $op: usize, $seen: $value, $time: *const T, _ticket: Ghost<int>) -> (r: i32)
            atomically (step) {
                (now: (Permission, Queue, Ticket)) -> (next: Result<
                    (Permission, Queue, Ghost<End>), (Permission, Queue, Ticket, vstd::invariant::OpenInvariantCredit)>),
                requires
                    now.0.id() == $module::id($a), now.1@.at == now.0.id(), now.2.id() == _ticket@,
                    // A zero wait cannot race a delayed store from an acquire-only exchange.
                    $seen != 0 $(|| $zero && now.0.relaxed().is_empty())?,
                    $op == now.1@.flag + 265 || ($op == now.1@.flag && $time@.addr == 0), $can,
                ensures
                    match next {
                        Err((p, q, t, _)) => p == now.0 && t.id() == now.2.id() && t.inside() != now.2.inside()
                            && if t.inside() { enters(now.1@, q@, p.value(), $seen as int) } else { leaves(now.1@, q@) },
                        Ok((p, q, end)) => p == now.0 && ended(now.1@, q@, end@) && (end@ is Out) == !now.2.inside(),
                    },
                outer_mask any,
                inner_mask none,
            },
            ensures
                next matches Ok((_, _, end)) && (end@ is Woken ==> r == 0 || r == 4 || r == 11),
                0 <= r <= 4095,
        $wait
        }

        $crate::kernel_calls! { @wake $value; wake($at: $place => $id, $act, $n) if $given => $wake }
    };
    (@wake $value:ident; wake($at:ident: $place:ty => $id:path, $act:ident, $n:ident) if $given:expr => $wake:block
     $(with ($right:ident: $witness:ty))?) => {
        verus! {
        #[verifier::external_body]
        #[verifier::atomic]
        #[inline(always)]
        fn kernel_wake($at: $place, $act: usize, $n: $value, Tracked(line): Tracked<&mut Queue>
            $(, Tracked($right): Tracked<$witness>)?)
            requires
                $id($at) == old(line)@.at, $act == old(line)@.flag + 1,
                $n == 1 || $n == 0x7fffffff, $given,
            ensures
                !understood(old(line)@.flag) ==> final(line)@ == old(line)@,
                understood(old(line)@.flag) ==> woke(old(line)@, final(line)@, $n as u32) && old(line)@.asleep <= 0x7fffffff,
            opens_invariants none
            no_unwind
        $wake
        }
    };
}
pub use kernel_calls;

/// The two futex calls of a lock that wakes one thread, made of `kernel_wait` and
/// `kernel_wake`: each thing that the kernel does is a step of `steps.rs`.
#[macro_export]
macro_rules! parking {
    ($module:ident, $atomic:ident, $value:ident; wake($act:ident) if $given:expr) => {
        verus! {
        /// Sleeps while the word is `value`. Afterwards the thread may have been
        /// woken, and then has to look at the word again.
        #[inline(always)]
        #[verifier::loop_isolation(false)]
        fn park(a: &$atomic, op: usize, value: $value, Tracked(inv): Tracked<&Marked>, Tracked(share): Tracked<Share>)
            -> (r: Tracked<Share>)
            requires
                inv.constant().lock.word == $module::id(a), op == inv.constant().lock.flag,
                (inv.constant().lock.view)(value as int) == awaited(), value != 0, may_owe(share, inv),
            ensures r@.id() == share.id(), may_owe(r@, inv),
        {
            let ghost id = share.id();
            // An option, and no name for the constant: the verifier fails on others.
            let tracked mut mine = Some(share);
            let tracked mut place = Some(ticket());
            let ghost seat = place->0.id();
            let tracked mut credit = vstd::invariant::create_open_invariant_credit();
            let _ = kernel_wait(a, op, value, core::ptr::null::<u8>(), Ghost(seat)) atomically loop |update|
                invariant
                    mine is Some, mine->0.id() == id, may_owe(mine->0, inv), place is Some, place->0.id() == seat,
                    place->0.inside() ==> has(mine->0, inv, nothing()),
            {
                let tracked mut more = None;
                open_atomic_invariant!(credit => inv => c => {
                    let ghost before = c.lock;
                    let tracked next = update((c.lock.word, c.lock.queue, place.tracked_take()));
                    let tracked m = mine.tracked_take();
                    match next {
                        Ok((word, queue, end)) => {
                            c.lock.word = word;
                            c.lock.queue = queue;
                            mine = Some(if end@ is Out { m } else { on_return(&mut c.lock, m, inv.constant().lock, before, end@) });
                        }
                        Err((word, queue, ticket, another)) => {
                            c.lock.word = word;
                            c.lock.queue = queue;
                            place = Some(ticket);
                            mine = Some(if place->0.inside() { on_sleep(&mut c.lock, m, inv.constant().lock, before) }
                                else { on_return(&mut c.lock, m, inv.constant().lock, before, End::Left) });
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

        /// Wakes one thread. The memory of the lock may be gone already.
        #[inline(always)]
        fn unpark(a: &$atomic, $act: usize, Tracked(inv): Tracked<&Marked>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
            requires
                inv.constant().lock.word == $module::id(a), $act == inv.constant().lock.flag + 1, has(share, inv, owing()),
                $given,
            ensures r@.id() == share.id(), has(r@, inv, nothing()),
        {
            let tracked mut share = share;
            open_atomic_invariant!(inv => c => {
                let ghost before = c.lock;
                kernel_wake(a, $act, 1, Tracked(&mut c.lock.queue));
                proof { share = on_wake(&mut c.lock, share, inv.constant().lock, before); }
            });
            Tracked(share)
        }
        }
    };
}
pub use parking;

/// The two futex calls of a lock whose release wakes all, in the same way with the
/// steps of `crowd_steps.rs`.
#[macro_export]
macro_rules! crowd_parking {
    ($module:ident, $atomic:ident, $value:ident; wake($at:ident: $place:ty => $id:path)) => {
        verus! {
        /// Sleeps while the word is `value`. The result is an error or 0.
        #[inline(always)]
        #[verifier::loop_isolation(false)]
        fn wait_in_crowd<T>(a: &$atomic, op: usize, value: $value, time: *const T, Tracked(inv): Tracked<&SharedCrowd>)
            -> (r: i32)
            requires
                inv.constant().word == $module::id(a), (inv.constant().view)(value as int).mark, value != 0,
                op == inv.constant().flag + 265 || (op == inv.constant().flag && time@.addr == 0),
            ensures 0 <= r <= 4095,
        {
            let tracked mut place = Some(ticket());
            let ghost seat = place->0.id();
            let tracked mut credit = vstd::invariant::create_open_invariant_credit();
            kernel_wait(a, op, value, time, Ghost(seat)) atomically loop |update|
                invariant place is Some, place->0.id() == seat,
            {
                let tracked mut more = None;
                open_atomic_invariant!(credit => inv => c => {
                    let ghost before = c;
                    let tracked next = update((c.word, c.queue, place.tracked_take()));
                    match next {
                        Ok((word, queue, end)) => {
                            c.word = word;
                            c.queue = queue;
                            on_crowd_return(&mut c, inv.constant(), before, end@);
                        }
                        Err((word, queue, ticket, another)) => {
                            c.word = word;
                            c.queue = queue;
                            place = Some(ticket);
                            if place->0.inside() { on_crowd_sleep(&mut c, inv.constant(), before) }
                            else { on_crowd_return(&mut c, inv.constant(), before, End::Left) }
                            more = Some(another);
                        }
                    }
                });
                match more {
                    None => break,
                    Some(another) => credit = another,
                }
            }
        }

        /// Wakes all. The memory of the lock may be gone already.
        #[inline(always)]
        fn wake_crowd($at: $place, op: usize, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
            -> (r: Tracked<Share>)
            requires
                inv.constant().word == $id($at), op == inv.constant().flag + 1,
                owns(share, inv, owing_all()) || owns(share, inv, nothing()),
            ensures r@.id() == share.id(), owns(r@, inv, nothing()),
        {
            let tracked mut share = share;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                kernel_wake($at, op, i32::MAX as $value, Tracked(&mut c.queue));
                proof { share = on_crowd_wake(&mut c, share, inv.constant(), before); }
            });
            Tracked(share)
        }
        }
    };
}
pub use crowd_parking;

/// The futex wait of an object with an invariant of its own. The component names
/// the type of the invariant and where its state has the word and the line. It
/// also has `place`, `sleeps_at`, `awaits`, `dozes`, `on_sleep` and `on_return`, which
/// say when a thread may sleep, what it has before, while and after it does so, and
/// that each thing that the kernel does is a step.
#[macro_export]
macro_rules! dozing {
    ($module:ident, $atomic:ident, $value:ident; $inv:ty; $c:ident => $word:expr, $queue:expr) => {
        verus! {
        /// Sleeps while the word is `value`. The result is an error or 0.
        #[inline(always)]
        #[verifier::loop_isolation(false)]
        fn park<T>(a: &$atomic, op: usize, value: $value, time: *const T, Tracked(inv): Tracked<&$inv>, Tracked(share): Tracked<Share>)
            -> (r: (i32, Tracked<Share>))
            requires
                place(inv.constant()).0 == $module::id(a), sleeps_at(inv.constant(), value as int), value != 0,
                op == place(inv.constant()).1 + 265 || (op == place(inv.constant()).1 && time@.addr == 0),
                awaits(share, inv.constant()),
            ensures r.1@.id() == share.id(), awaits(r.1@, inv.constant()),
        {
            hide($crate::proof::history::history);
            let ghost id = share.id();
            // An option, and no name for the constant: the verifier fails on others.
            let tracked mut mine = Some(share);
            let tracked mut ticket_ = Some(ticket());
            let ghost seat = ticket_->0.id();
            let tracked mut credit = vstd::invariant::create_open_invariant_credit();
            let code = kernel_wait(a, op, value, time, Ghost(seat)) atomically loop |update|
                invariant
                    mine is Some, mine->0.id() == id, ticket_ is Some, ticket_->0.id() == seat,
                    if ticket_->0.inside() { dozes(mine->0, inv.constant()) } else { awaits(mine->0, inv.constant()) },
            {
                let tracked mut more = None;
                open_atomic_invariant!(credit => inv => $c => {
                    let ghost before = $c;
                    let tracked next = update(($word, $queue, ticket_.tracked_take()));
                    let tracked m = mine.tracked_take();
                    match next {
                        Ok((word, queue, end)) => {
                            $word = word;
                            $queue = queue;
                            mine = Some(if end@ is Out { m } else { on_return(&mut $c, m, inv.constant(), before, end@) });
                        }
                        Err((word, queue, ticket, another)) => {
                            $word = word;
                            $queue = queue;
                            ticket_ = Some(ticket);
                            mine = Some(if ticket_->0.inside() { on_sleep(&mut $c, m, inv.constant(), before) }
                                else { on_return(&mut $c, m, inv.constant(), before, End::Left) });
                            more = Some(another);
                        }
                    }
                });
                match more {
                    None => break,
                    Some(another) => credit = another,
                }
            };
            (code, Tracked(mine.tracked_unwrap()))
        }
        }
    };
}
pub use dozing;
