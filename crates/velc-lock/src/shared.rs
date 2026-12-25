//! Ghost state of one lock whose word is only used as `steps.rs` says. An atomic operation can reach the word only by
//! opening `Shared`, and closing it needs a sound state again. Nothing here is
//! executed.
use super::{ledger::*, steps::*, word::Permission};
use vstd::{invariant::*, prelude::*, resource::Loc};

verus! {

pub ghost struct Names {
    pub word: int,
    pub book: Loc,
    /// What a value of the word means: `free`, `owned` or `awaited`.
    pub view: spec_fn(int) -> int,
}

pub tracked struct State {
    pub word: Permission,
    pub book: Book,
    pub ghost asleep: nat,
    pub ghost taken: nat,
}

pub open spec fn room(k: Names, s: State) -> Room {
    let t = totals(s.book);
    Room { v: (k.view)(s.word.value()), asleep: s.asleep, one: t.one, awake: t.awake, held: t.held, taken: s.taken }
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        s.word.id() == k.word && kept(s.book, k.book) && sound(room(k, s))
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

/// The thread owns the lock. There is one such share at a time.
pub open spec fn owner() -> Counts { Counts { held: 1, ..nothing() } }
/// It was woken and has to look at the word again.
pub open spec fn woken() -> Counts { Counts { awake: 1, ..nothing() } }
/// It released the lock and has to wake a thread.
pub open spec fn owing() -> Counts { Counts { one: 1, ..nothing() } }

pub open spec fn duty(share: Share, k: Names) -> bool { share.has(k.book, nothing()) || share.has(k.book, woken()) }

/// Only the word changed since `before`.
pub open spec fn moved(before: State, s: State, k: Names, v: int) -> bool {
    Rule::inv(k, before) && s.word.id() == k.word && (k.view)(s.word.value()) == v && s.book == before.book
        && s.asleep == before.asleep && s.taken == before.taken
}

pub proof fn on_take(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires moved(before, *old(s), k, owned()), (k.view)(before.word.value()) == free(), share.has(k.book, nothing()),
    ensures Rule::inv(k, *final(s)), out.has(k.book, owner()),
{
    let t = totals(s.book);
    let tracked out = settle(&mut s.book, share, k.book, nothing(), Counts { held: t.held + 1, ..t }, owner());
    s.taken = s.taken + 1;
    assert(take_step(room(k, before), room(k, *s)));
    step_is_sound(room(k, before), room(k, *s));
    out
}

pub proof fn on_claim(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires moved(before, *old(s), k, awaited()), duty(share, k),
    ensures
        Rule::inv(k, *final(s)),
        out.has(k.book, if (k.view)(before.word.value()) == free() { owner() } else { nothing() }),
{
    let t = totals(s.book);
    let is_woken = !share.has(k.book, nothing());
    let got = if (k.view)(before.word.value()) == free() { 1nat } else { 0 };
    let tracked out = settle(&mut s.book, share, k.book, if is_woken { woken() } else { nothing() },
        Counts { awake: if is_woken { (t.awake - 1) as nat } else { t.awake }, held: t.held + got, ..t },
        Counts { held: got, ..nothing() });
    s.taken = s.taken + got;
    assert(claim_step(room(k, before), room(k, *s), is_woken));
    step_is_sound(room(k, before), room(k, *s));
    out
}

pub proof fn on_release(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires moved(before, *old(s), k, free()), share.has(k.book, owner()),
    ensures
        Rule::inv(k, *final(s)),
        out.has(k.book, if (k.view)(before.word.value()) == awaited() { owing() } else { nothing() }),
{
    let t = totals(s.book);
    let debt = if (k.view)(before.word.value()) == awaited() { 1nat } else { 0 };
    let tracked out = settle(&mut s.book, share, k.book, owner(),
        Counts { held: (t.held - 1) as nat, one: t.one + debt, ..t }, Counts { one: debt, ..nothing() });
    assert(release_step(room(k, before), room(k, *s)));
    step_is_sound(room(k, before), room(k, *s));
    out
}

}
