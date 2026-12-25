//! Locks whose release wakes everybody: steps, ghost state and invariant.
//!
//! The meaning of a word is given by `View`: how many threads share the lock,
//! whether one thread has it alone, and whether the word has the mark that a
//! thread may sleep. Every change of the word is a `move_step`: whoever removes
//! the mark owes a wakeup of all. Nothing here is executed.
use super::{ledger::*, word::Permission};
use vstd::{invariant::*, prelude::*, resource::Loc};

verus! {

pub ghost struct Meaning { pub held: nat, pub sole: nat, pub mark: bool }

pub ghost struct Crowd {
    pub now: Meaning,
    /// Threads that sleep in the kernel.
    pub asleep: nat,
    /// Wakeups of all threads that are still owed.
    pub all: nat,
}

/// Nobody shares the lock with a thread that has it alone, and a sleeping
/// thread is announced in the word or about to be woken.
pub open spec fn calm(r: Crowd) -> bool {
    &&& r.now.sole <= 1
    &&& r.now.sole == 1 ==> r.now.held == 0
    &&& r.asleep > 0 ==> r.now.mark || r.all > 0
}

pub open spec fn alone_or_shared(m: Meaning) -> bool { m.sole <= 1 && (m.sole == 1 ==> m.held == 0) }

pub open spec fn move_step(a: Crowd, b: Crowd) -> bool {
    alone_or_shared(b.now)
        && b == Crowd { now: b.now, all: a.all + if a.now.mark && !b.now.mark { 1nat } else { 0 }, ..a }
}

/// The kernel compares the word and adds the thread to the queue in one step.
pub open spec fn crowd_sleep_step(a: Crowd, b: Crowd) -> bool {
    a.now.mark && b == Crowd { asleep: a.asleep + 1, ..a }
}

/// A deadline or a signal ends the sleep.
pub open spec fn crowd_leave_step(a: Crowd, b: Crowd) -> bool {
    a.asleep > 0 && b == Crowd { asleep: (a.asleep - 1) as nat, ..a }
}

pub open spec fn crowd_wake_step(a: Crowd, b: Crowd) -> bool {
    a.all > 0 && b == Crowd { all: (a.all - 1) as nat, asleep: 0, ..a }
}

pub open spec fn crowd_step(a: Crowd, b: Crowd) -> bool {
    a == b || move_step(a, b) || crowd_sleep_step(a, b) || crowd_leave_step(a, b) || crowd_wake_step(a, b)
}

/// This covers the kernel's steps too, so trusting them adds no contradiction.
pub proof fn crowd_stays_calm(a: Crowd, b: Crowd)
    requires calm(a), crowd_step(a, b),
    ensures calm(b),
{
}

pub ghost struct CrowdNames { pub word: int, pub book: Loc, pub view: spec_fn(int) -> Meaning }

pub tracked struct CrowdState {
    pub word: Permission,
    pub book: Book,
    pub ghost asleep: nat,
}

pub open spec fn crowd(k: CrowdNames, s: CrowdState) -> Crowd {
    Crowd { now: (k.view)(s.word.value()), asleep: s.asleep, all: totals(s.book).all }
}

pub struct CrowdRule;

impl InvariantPredicate<CrowdNames, CrowdState> for CrowdRule {
    #[inline(always)]
    open spec fn inv(k: CrowdNames, s: CrowdState) -> bool {
        &&& s.word.id() == k.word
        &&& kept(s.book, k.book)
        &&& totals(s.book).held == crowd(k, s).now.held
        &&& totals(s.book).sole == crowd(k, s).now.sole
        &&& calm(crowd(k, s))
    }
}

pub type SharedCrowd = AtomicInvariant<CrowdNames, CrowdState, CrowdRule>;

pub open spec fn reader() -> Counts { Counts { held: 1, ..nothing() } }
pub open spec fn writer() -> Counts { Counts { sole: 1, ..nothing() } }
pub open spec fn owing_all() -> Counts { Counts { all: 1, ..nothing() } }

/// The word changed. `had` and `gets` are the thread's parts of the lock.
pub proof fn on_move(tracked s: &mut CrowdState, tracked share: Share, k: CrowdNames, before: CrowdState, had: Counts, gets: Counts)
    -> (tracked out: Share)
    requires
        CrowdRule::inv(k, before),
        old(s).word.id() == k.word, old(s).book == before.book, old(s).asleep == before.asleep,
        share.has(k.book, had),
        had == (Counts { held: had.held, sole: had.sole, ..nothing() }),
        gets == (Counts { held: gets.held, sole: gets.sole, ..nothing() }),
        within(had, totals(before.book)) ==> {
            let (a, b) = (crowd(k, before).now, crowd(k, *old(s)).now);
            a.held + gets.held == b.held + had.held && a.sole + gets.sole == b.sole + had.sole && alone_or_shared(b)
        },
    ensures
        CrowdRule::inv(k, *final(s)),
        within(had, totals(before.book)),
        out.has(k.book, if crowd(k, before).now.mark && !crowd(k, *old(s)).now.mark { sum(gets, owing_all()) } else { gets }),
{
    let t = totals(s.book);
    let (a, b) = (crowd(k, before).now, crowd(k, *s).now);
    let debt = if a.mark && !b.mark { owing_all() } else { nothing() };
    let tracked out = settle(&mut s.book, share, k.book, had,
        Counts { held: b.held, sole: b.sole, all: t.all + debt.all, ..t }, sum(gets, debt));
    assert(move_step(crowd(k, before), crowd(k, *s)));
    crowd_stays_calm(crowd(k, before), crowd(k, *s));
    out
}

}
