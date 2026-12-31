//! Ghost state of one lock whose release wakes everybody.
//!
//! As in `shared.rs`: the invariant holds the word, the kernel's line and the
//! history of `crowd_steps.rs`, so every change of the word or the line is a
//! `crowd_step`. Woken threads owe nothing, because all are awake. Nothing here
//! is executed.
use super::{
    Storage,
    crowd_steps::*,
    futex::*,
    history::*,
    ledger::*,
    view::{Transfer, Write, covers_publication, last, sequence_start},
    word::{Permission, log},
};
use vstd::{invariant::*, prelude::*, resource::Loc};

verus! {

pub ghost struct CrowdNames {
    pub word: int,
    /// The bit of the futex operations that says who shares the lock.
    pub flag: u32,
    pub book: Loc,
    pub history: int,
    pub view: spec_fn(int) -> Meaning,
}

pub tracked struct CrowdState {
    pub word: Permission,
    pub queue: Queue,
    pub book: Book,
    pub history: History<Crowd>,
    pub ghost published: Option<Write>,
}

#[inline(always)]
pub open spec fn crowd(k: CrowdNames, s: CrowdState) -> Crowd {
    Crowd { now: (k.view)(s.word.value()), asleep: s.queue@.asleep, all: totals(s.book).all }
}

/// Every value of the word was the state at some time.
#[inline(always)]
pub open spec fn recorded(k: CrowdNames, word: Permission, h: Seq<Crowd>) -> bool {
    forall|v: int| #[trigger] word.past().contains(v) ==> exists|i: int| 0 <= i < h.len() && (#[trigger] h[i]).now == (k.view)(v)
}

pub struct CrowdRule;

impl InvariantPredicate<CrowdNames, CrowdState> for CrowdRule {
    #[inline(always)]
    open spec fn inv(k: CrowdNames, s: CrowdState) -> bool {
        &&& s.word.id() == k.word
        &&& s.queue@.at == k.word && s.queue@.flag == k.flag
        &&& kept(s.book, k.book)
        &&& totals(s.book).held == crowd(k, s).now.held
        &&& totals(s.book).sole == crowd(k, s).now.sole
        &&& s.history.id() == k.history && history(s.history.all())
        &&& word_history(k.view, s.history.all())
        &&& s.history.now() == crowd(k, s)
        &&& calm(crowd(k, s))
        &&& recorded(k, s.word, s.history.all())
        &&& sequence_start(s.word) == 0 && log(s.word).len() > 0
        &&& s.published matches Some(w) ==> w.word == k.word && 0 <= w.index <= last(s.word).index
        // So who finds with an acquire that it is done has evidence for it.
        &&& forall|v: int| #[trigger] s.word.relaxed().contains(v) ==> !(k.view)(v).done
        // A kernel without private futexes puts nobody to sleep.
        &&& !understood(k.flag) ==> s.queue@.asleep == 0
    }
}

pub type SharedCrowd = AtomicInvariant<CrowdNames, CrowdState, CrowdRule>;

#[inline(always)]
pub open spec fn reader() -> Counts { Counts { held: 1, ..nothing() } }
#[inline(always)]
pub open spec fn writer() -> Counts { Counts { sole: 1, ..nothing() } }
#[inline(always)]
pub open spec fn owing_all() -> Counts { Counts { all: 1, ..nothing() } }
#[inline(always)]
pub open spec fn part(alone: bool) -> Counts { if alone { writer() } else { reader() } }

/// The lock was in the state of `past` at some time.
#[inline(always)]
pub open spec fn was(k: CrowdNames, past: Past<Crowd>, now: Meaning) -> bool {
    past.id() == k.history && past.state().now == now
}

/// A new lock: nobody uses it and nobody sleeps.
#[inline(always)]
pub proof fn open_crowd(tracked word: Permission, tracked queue: Queue, view: spec_fn(int) -> Meaning) -> (tracked out: SharedCrowd)
    requires
        view(word.value()) == unused(), word.past() == set![word.value()], word.relaxed() == Set::<int>::empty(),
        sequence_start(word) == 0, log(word).len() == 1,
        queue@ == (Line { at: word.id(), flag: queue@.flag, asleep: 0, woken: 0 }),
    ensures
        out.constant().word == word.id(), out.constant().flag == queue@.flag, out.constant().view == view,
{
    let tracked book = new_book();
    let tracked history = History::begin(Crowd { now: unused(), asleep: 0, all: 0 });
    let k = CrowdNames { word: word.id(), flag: queue@.flag, book: book.loc(), history: history.id(), view };
    let tracked s = CrowdState { word, queue, book, history, published: None };
    assert(s.history.all()[0].now == view(s.word.value()));
    assert(word_state(view, s.history.all()[0].now));
    AtomicInvariant::new(k, s, 0)
}

/// Only the word may differ, as after an atomic operation on it.
#[inline(always)]
pub open spec fn crowd_same_but_word(a: CrowdState, b: CrowdState) -> bool {
    b == CrowdState { word: b.word, ..a } && b.word.id() == a.word.id()
        && b.word.past() == a.word.past().insert(b.word.value())
        && sequence_start(b.word) == sequence_start(a.word) && log(b.word).len() == log(a.word).len() + 1
        && (forall|v: int| #[trigger] b.word.relaxed().contains(v) ==> a.word.relaxed().contains(v) || v == b.word.value())
}

/// A write that says that all is done has to release.
#[inline(always)]
pub open spec fn declared(k: CrowdNames, word: Permission) -> bool {
    (k.view)(word.value()).done ==> !word.relaxed().contains(word.value())
}

/// Only the kernel's line may differ, as after a futex call.
#[inline(always)]
pub open spec fn crowd_same_but_queue(a: CrowdState, b: CrowdState) -> bool {
    b == CrowdState { queue: b.queue, ..a } && b.queue@.at == a.queue@.at && b.queue@.flag == a.queue@.flag
}

/// One step: the history gets its new state, and the thread's share and the
/// totals change by the same amount. `before` is the state before the operation.
proof fn follow_crowd(tracked s: &mut CrowdState, tracked share: Share, k: CrowdNames, before: CrowdState, had: Counts,
    gets: Counts, total: Counts) -> (tracked out: Share)
    requires
        CrowdRule::inv(k, before), old(s).book == before.book, old(s).history == before.history,
        crowd_same_but_word(before, *old(s)) || crowd_same_but_queue(before, *old(s)),
        share.has(k.book, had), within(had, totals(before.book)) ==> declared(k, old(s).word),
        within(had, totals(before.book)) ==> {
            let next = Crowd { now: (k.view)(old(s).word.value()), asleep: old(s).queue@.asleep, all: total.all };
            &&& sum(total, had) == sum(totals(before.book), gets)
            &&& total.held == next.now.held && total.sole == next.now.sole
            &&& crowd_step(crowd(k, before), next)
            &&& !understood(k.flag) ==> next.asleep == 0
        },
    ensures CrowdRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, gets), final(s).word == old(s).word,
        final(s).published == before.published,
{
    let tracked out = settle(&mut s.book, share, k.book, had, total, gets);
    let next = crowd(k, *s);
    crowd_stays_calm(crowd(k, before), next);
    s.history.follow(next);
    let (h, g) = (before.history.all(), s.history.all());
    assert(word_state(k.view, next.now));
    assert forall|i: int| 0 <= i < g.len() implies word_state(k.view, (#[trigger] g[i]).now) by {
        if i < h.len() {
            assert(g[i] == h[i]);
        } else {
            assert(g[i] == next);
        }
    }
    assert forall|v: int| #[trigger] s.word.past().contains(v) implies
        exists|i: int| 0 <= i < g.len() && (#[trigger] g[i]).now == (k.view)(v) by {
        if before.word.past().contains(v) {
            let i = choose|i: int| 0 <= i < h.len() && (#[trigger] h[i]).now == (k.view)(v);
            assert(g[i] == h[i]);
        } else {
            assert(g[g.len() - 1].now == (k.view)(v));
        }
    }
    out
}

/// The thread got its part of the lock.
#[inline(always)]
pub proof fn on_enter(tracked s: &mut CrowdState, tracked share: Share, tracked transfer: Transfer<Storage>,
    k: CrowdNames, before: CrowdState, alone: bool) -> (tracked out: Share)
    requires
        CrowdRule::inv(k, before), crowd_same_but_word(before, *old(s)), share.has(k.book, nothing()),
        before.published matches Some(w) ==> transfer.sequence() matches Some(receipt) && covers_publication(receipt, w),
        ({
            let (a, b) = ((k.view)(before.word.value()), (k.view)(old(s).word.value()));
            &&& !a.done && a.sole == 0 && (alone ==> a.held == 0)
            &&& b == if alone { Meaning { sole: 1, ..a } } else { Meaning { held: a.held + 1, ..a } }
        }),
    ensures CrowdRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, part(alone)),
        final(s).published == before.published,
{
    let t = totals(s.book);
    let next = Crowd { now: (k.view)(s.word.value()), ..crowd(k, before) };
    assert(enter_step(crowd(k, before), next, alone));
    follow_crowd(s, share, k, before, nothing(), part(alone), sum(t, part(alone)))
}

/// The thread gave its part back. It owes a wakeup of all if it removed the mark.
#[inline(always)]
pub proof fn on_exit(tracked s: &mut CrowdState, tracked share: Share, tracked transfer: Transfer<Storage>,
    k: CrowdNames, before: CrowdState, alone: bool) -> (tracked out: Share)
    requires
        CrowdRule::inv(k, before), crowd_same_but_word(before, *old(s)), share.has(k.book, part(alone)), declared(k, old(s).word),
        transfer.publication() == Some(last(old(s).word)),
        ({
            let (a, b) = ((k.view)(before.word.value()), (k.view)(old(s).word.value()));
            let left = if alone { 0nat } else { (a.held - 1) as nat };
            // The thread is one of those that have the lock.
            (if alone { a.sole == 1 } else { a.held > 0 }) ==>
                b == (Meaning { held: left, sole: 0, mark: a.mark && left > 0, done: b.done }) && (b.done ==> alone)
        }),
    ensures
        CrowdRule::inv(k, *final(s)), out.id() == share.id(),
        out.has(k.book, if (k.view)(before.word.value()).mark && !(k.view)(old(s).word.value()).mark { owing_all() }
            else { nothing() }),
        final(s).word == old(s).word, final(s).published == transfer.publication(),
{
    let (t, a) = (totals(s.book), crowd(k, before));
    let now = (k.view)(s.word.value());
    let debt = if a.now.mark && !now.mark { owing_all() } else { nothing() };
    let total = Counts { held: now.held, sole: now.sole, all: t.all + debt.all, ..t };
    let next = Crowd { now, all: total.all, ..a };
    assert(within(part(alone), t) ==> leave_step(a, next, alone, now.done));
    let tracked out = follow_crowd(s, share, k, before, part(alone), debt, total);
    s.published = transfer.publication();
    out
}

/// The thread announced that it is going to sleep, or found the mark there.
#[inline(always)]
pub proof fn on_announce(tracked s: &mut CrowdState, tracked share: Share, k: CrowdNames, before: CrowdState)
    -> (tracked out: Share)
    requires
        CrowdRule::inv(k, before), crowd_same_but_word(before, *old(s)), share.has(k.book, nothing()),
        ({
            let (a, b) = ((k.view)(before.word.value()), (k.view)(old(s).word.value()));
            has_owner(a) && b == Meaning { mark: true, ..a }
        }),
    ensures CrowdRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
        final(s).published == before.published,
{
    let next = Crowd { now: (k.view)(s.word.value()), ..crowd(k, before) };
    assert(announce_step(crowd(k, before), next));
    let t = totals(s.book);
    follow_crowd(s, share, k, before, nothing(), nothing(), t)
}

/// The kernel compared the word and put the thread in the line.
#[inline(always)]
pub proof fn on_crowd_sleep(tracked s: &mut CrowdState, k: CrowdNames, before: CrowdState)
    requires
        CrowdRule::inv(k, before), crowd_same_but_queue(before, *old(s)), (k.view)(before.word.value()).mark,
        understood(k.flag), old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures CrowdRule::inv(k, *final(s)), final(s).published == before.published,
{
    let t = totals(s.book);
    let next = Crowd { asleep: s.queue@.asleep, ..crowd(k, before) };
    assert(crowd_sleep_step(crowd(k, before), next));
    let tracked none = no_share(k.book);
    follow_crowd(s, none, k, before, nothing(), nothing(), t);
}

/// The call of a thread that may have slept is over.
#[inline(always)]
pub proof fn on_crowd_return(tracked s: &mut CrowdState, k: CrowdNames, before: CrowdState, end: End)
    requires
        CrowdRule::inv(k, before), crowd_same_but_queue(before, *old(s)), ended(before.queue@, old(s).queue@, end),
    ensures CrowdRule::inv(k, *final(s)), final(s).published == before.published,
{
    let t = totals(s.book);
    let next = Crowd { asleep: s.queue@.asleep, ..crowd(k, before) };
    assert(crowd_step(crowd(k, before), next)) by {
        if end is Left { assert(crowd_leave_step(crowd(k, before), next)); }
    }
    let tracked none = no_share(k.book);
    follow_crowd(s, none, k, before, nothing(), nothing(), t);
}

/// The kernel did a wakeup of all. The thread may owe one.
#[inline(always)]
pub proof fn on_crowd_wake(tracked s: &mut CrowdState, tracked share: Share, k: CrowdNames, before: CrowdState)
    -> (tracked out: Share)
    requires
        CrowdRule::inv(k, before), crowd_same_but_queue(before, *old(s)), old(s).queue@.asleep == 0,
        share.has(k.book, owing_all()) || share.has(k.book, nothing()),
    ensures CrowdRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
        final(s).published == before.published,
{
    let t = totals(s.book);
    if share.has(k.book, nothing()) {
        assert(crowd_stir_step(crowd(k, before), Crowd { asleep: 0, ..crowd(k, before) }));
        return follow_crowd(s, share, k, before, nothing(), nothing(), t);
    }
    let total = Counts { all: (t.all - 1) as nat, ..t };
    let next = Crowd { asleep: 0, all: total.all, ..crowd(k, before) };
    assert(within(owing_all(), t) ==> crowd_wake_step(crowd(k, before), next));
    follow_crowd(s, share, k, before, owing_all(), nothing(), total)
}

/// Evidence that the word meant this at some time.
#[inline(always)]
pub proof fn recall(tracked s: &CrowdState, k: CrowdNames, v: int) -> (tracked out: Past<Crowd>)
    requires CrowdRule::inv(k, *s), s.word.past().contains(v),
    ensures was(k, out, (k.view)(v)),
{
    let h = s.history.all();
    let i = choose|i: int| 0 <= i < h.len() && (#[trigger] h[i]).now == (k.view)(v);
    s.history.remember(i)
}

}
