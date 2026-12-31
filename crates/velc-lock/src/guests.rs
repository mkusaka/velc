//! Ghost state of the count in `vm.rs`.
//!
//! The first word is the number of threads that are inside, and the second the number of
//! those that wait for them. A thread leaves its `Present` here while it is one of them, so
//! there are not more than there are threads. Whoever makes the first word 0 owes a wakeup of
//! all, until it finds that nobody waits. So a thread sleeps only while somebody is
//! inside or a wakeup is on its way. Nothing here is executed.
use super::super::{
    proof::{
        End, Share,
        futex::*,
        history::{History, history},
        ledger::*,
        word::{Permission, log},
    },
    seen::{Present, calls, everywhere},
};
use super::vm_steps::{self, Vm};
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    resource::{Loc, map::*},
};

verus! {

pub ghost struct Names {
    pub inside: int,
    pub waiting: int,
    pub guests: Loc,
    pub visitors: Loc,
    pub book: Loc,
}

/// A thread that is inside, by its number.
pub type Guest = GhostPointsTo<int, ()>;
/// One that waits.
pub type Visitor = GhostPointsTo<int, ()>;

pub tracked struct State {
    pub inside: Permission,
    pub waiting: Permission,
    pub queue: Queue,
    pub book: Book,
    pub guests: GhostMapAuth<int, ()>,
    pub visitors: GhostMapAuth<int, ()>,
    pub bodies: Map<int, Present>,
    /// What the threads in the kernel left here: any one is as good as another.
    pub resting: Map<int, Visitor>,
    pub progress: History<Vm>,
    pub ghost zero_reads: nat,
}

#[inline(always)]
pub open spec fn snapshot(s: State) -> Vm {
    Vm { inside: s.inside.value() as nat, waiting: s.waiting.value() as nat,
        asleep: s.queue@.asleep, debt: totals(s.book).all, zero_reads: s.zero_reads }
}

#[inline(always)]
pub open spec fn body(s: State, id: int) -> bool {
    s.bodies.dom().contains(id) && calls(s.bodies[id]) && s.bodies[id].key() == id
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        &&& s.inside.id() == k.inside && s.waiting.id() == k.waiting
        &&& s.guests.id() == k.guests && s.visitors.id() == k.visitors && kept(s.book, k.book)
        &&& s.queue@.at == k.inside && s.queue@.flag == 128
        &&& s.guests@.dom().len() == s.inside.value() && s.visitors@.dom().len() == s.waiting.value()
        &&& forall|i: int| #[trigger] s.guests@.dom().contains(i) ==> body(s, i) && !s.visitors@.dom().contains(i)
        &&& forall|i: int| #[trigger] s.visitors@.dom().contains(i) ==> body(s, i)
        &&& forall|i: int| #[trigger] s.bodies.dom().contains(i) ==> body(s, i)
        &&& forall|i: int| #[trigger] s.resting.dom().contains(i) ==>
            s.resting[i].id() == k.visitors && s.resting[i].key() == i && s.visitors@.dom().contains(i)
        &&& s.resting.dom().len() == s.queue@.asleep + s.queue@.woken
        &&& s.queue@.asleep > 0 ==> s.inside.value() > 0 || totals(s.book).all > 0
        &&& history(s.progress.all()) && s.progress.now() == snapshot(s)
        // A kernel without private futexes puts nobody to sleep.
        &&& !understood(128) ==> s.queue@.asleep == 0
    }
}

pub type Count = AtomicInvariant<Names, State, Rule>;

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { everywhere::<Count>(); }

#[inline(always)]
pub open spec fn owing_all() -> Counts { Counts { all: 1, ..nothing() } }

/// At the beginning nobody is there.
#[inline(always)]
pub proof fn open_count(tracked inside: Permission, tracked waiting: Permission, tracked queue: Queue) -> (tracked out: Count)
    requires
        inside.value() == 0, waiting.value() == 0, queue@ == (Line { at: inside.id(), flag: 128, asleep: 0, woken: 0 }),
    ensures out.constant().inside == inside.id(), out.constant().waiting == waiting.id(),
{
    let tracked book = new_book();
    let tracked (guests, _) = GhostMapAuth::new(Map::<int, ()>::empty());
    let tracked (visitors, _) = GhostMapAuth::new(Map::<int, ()>::empty());
    let k = Names { inside: inside.id(), waiting: waiting.id(), guests: guests.id(), visitors: visitors.id(), book: book.loc() };
    let tracked progress = History::begin(vm_steps::empty());
    let tracked s = State { inside, waiting, queue, book, guests, visitors, progress, zero_reads: 0,
        bodies: Map::tracked_empty(), resting: Map::tracked_empty() };
    AtomicInvariant::new(k, s, 0)
}

proof fn follow(tracked s: &mut State, before: State)
    requires history(before.progress.all()), before.progress.now() == snapshot(before),
        old(s).progress == before.progress, vm_steps::step(snapshot(before), snapshot(*old(s))),
    ensures *final(s) == (State { progress: final(s).progress, ..*old(s) }),
        history(final(s).progress.all()), final(s).progress.now() == snapshot(*final(s)),
{
    let after = snapshot(*s);
    s.progress.follow(after);
}

/// Every thread that is counted is another one, so there is room for one more.
#[inline(always)]
pub proof fn on_come(tracked s: &State, tracked who: &mut Present, k: Names)
    requires Rule::inv(k, *s), calls(*old(who)),
    ensures
        final(who)@ == old(who)@, final(who).id() == old(who).id(), !s.bodies.dom().contains(final(who).key()),
        s.inside.value() < u32::MAX, s.waiting.value() < u32::MAX,
{
    broadcast use vstd::set_lib::range_set_properties;
    let all = Set::<int>::range(1, 0x4000_0000);
    assert forall|i: int| #[trigger] s.guests@.dom().contains(i) implies all.contains(i) by { assert(body(*s, i)); }
    assert forall|i: int| #[trigger] s.visitors@.dom().contains(i) implies all.contains(i) by { assert(body(*s, i)); }
    vstd::set_lib::lemma_len_subset(s.guests@.dom(), all);
    vstd::set_lib::lemma_len_subset(s.visitors@.dom(), all);
    if s.bodies.dom().contains(who.key()) {
        who.disjoint(s.bodies.tracked_borrow(who.key()));
    }
}

/// The thread is inside.
#[inline(always)]
pub proof fn on_enter(tracked s: &mut State, tracked who: Present, k: Names, before: State) -> (tracked out: Guest)
    requires
        Rule::inv(k, before), *old(s) == (State { inside: old(s).inside, ..before }), old(s).inside.id() == k.inside,
        old(s).inside.value() == before.inside.value() + 1, calls(who), !before.bodies.dom().contains(who.key()),
    ensures Rule::inv(k, *final(s)), out.id() == k.guests,
{
    let id = who.key();
    assert(!before.guests@.dom().contains(id) && !before.visitors@.dom().contains(id));
    let tracked guest = s.guests.insert(id, ());
    s.bodies.tracked_insert(id, who);
    assert forall|i: int| #[trigger] s.guests@.dom().contains(i) implies body(*s, i) && !s.visitors@.dom().contains(i) by {
        if i != id { assert(body(before, i)); }
    }
    assert forall|i: int| #[trigger] s.visitors@.dom().contains(i) implies body(*s, i) by { assert(body(before, i)); }
    follow(s, before);
    guest
}

/// Who is inside is in the count.
#[inline(always)]
pub proof fn on_inside(tracked s: &State, tracked guest: &Guest, k: Names)
    requires Rule::inv(k, *s), guest.id() == k.guests,
    ensures s.inside.value() > 0, s.guests@.dom().contains(guest.key()),
{
    guest.agree(&s.guests);
    vstd::set::lemma_set_contains_len(s.guests@.dom(), guest.key());
}

/// The thread left. The last one owes a wakeup.
#[inline(always)]
pub proof fn on_leave(tracked s: &mut State, tracked guest: Guest, k: Names, before: State) -> (tracked out: (Present, Share))
    requires
        Rule::inv(k, before), *old(s) == (State { inside: old(s).inside, ..before }), old(s).inside.id() == k.inside,
        old(s).inside.value() == before.inside.value() - 1, guest.id() == k.guests,
    ensures
        Rule::inv(k, *final(s)), calls(out.0),
        out.1.has(k.book, if before.inside.value() == 1 { owing_all() } else { nothing() }),
{
    let id = guest.key();
    guest.agree(&s.guests);
    assert(s.guests@.dom().contains(id) && body(before, id));
    vstd::set::lemma_set_contains_len(s.guests@.dom(), id);
    s.guests.delete_points_to(guest);
    let tracked who = s.bodies.tracked_remove(id);
    assert forall|i: int| #[trigger] s.guests@.dom().contains(i) implies body(*s, i) && !s.visitors@.dom().contains(i) by {
        assert(before.guests@.dom().contains(i) && body(before, i));
    }
    assert forall|i: int| #[trigger] s.visitors@.dom().contains(i) implies body(*s, i) by { assert(body(before, i)); }
    let t = totals(s.book);
    let tracked mine = no_share(k.book);
    let tracked mine = if before.inside.value() == 1 {
        settle(&mut s.book, mine, k.book, nothing(), Counts { all: t.all + 1, ..t }, owing_all())
    } else { mine };
    follow(s, before);
    (who, mine)
}

/// It found that nobody waits, so nobody sleeps and nothing is owed.
#[inline(always)]
pub proof fn on_nobody(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), *old(s) == (State { waiting: old(s).waiting, ..before }), old(s).waiting.id() == k.waiting,
        old(s).waiting.value() == before.waiting.value(), before.waiting.value() == 0, share.has(k.book, owing_all()),
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    if s.resting.dom().len() > 0 {
        let i = s.resting.dom().choose();
        assert(s.resting.dom().contains(i));
        vstd::set::lemma_set_contains_len(s.visitors@.dom(), i);
    }
    assert(s.queue@.asleep == 0);
    let t = totals(s.book);
    let tracked out = settle(&mut s.book, share, k.book, owing_all(), Counts { all: (t.all - 1) as nat, ..t }, nothing());
    follow(s, before);
    out
}

/// The kernel did the wakeup that the thread owes.
#[inline(always)]
pub proof fn on_wake(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), *old(s) == (State { queue: old(s).queue, ..before }), share.has(k.book, owing_all()),
        if understood(128) { woke(before.queue@, old(s).queue@, 0x7fff_ffff) && before.queue@.asleep <= 0x7fff_ffff }
        else { old(s).queue@ == before.queue@ },
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    let t = totals(s.book);
    let tracked out = settle(&mut s.book, share, k.book, owing_all(), Counts { all: (t.all - 1) as nat, ..t }, nothing());
    assert(s.queue@.asleep == 0);
    follow(s, before);
    out
}

/// The thread says that it waits.
#[inline(always)]
pub proof fn on_count(tracked s: &mut State, tracked who: Present, k: Names, before: State) -> (tracked out: Visitor)
    requires
        Rule::inv(k, before), *old(s) == (State { waiting: old(s).waiting, ..before }), old(s).waiting.id() == k.waiting,
        old(s).waiting.value() == before.waiting.value() + 1, calls(who), !before.bodies.dom().contains(who.key()),
    ensures Rule::inv(k, *final(s)), out.id() == k.visitors,
{
    let id = who.key();
    assert(!before.guests@.dom().contains(id) && !before.visitors@.dom().contains(id));
    let tracked visitor = s.visitors.insert(id, ());
    s.bodies.tracked_insert(id, who);
    assert forall|i: int| #[trigger] s.guests@.dom().contains(i) implies body(*s, i) && !s.visitors@.dom().contains(i) by {
        assert(body(before, i));
    }
    assert forall|i: int| #[trigger] s.visitors@.dom().contains(i) implies body(*s, i) by {
        if i != id { assert(body(before, i)); }
    }
    follow(s, before);
    visitor
}

/// Who waits is in the count.
#[inline(always)]
pub proof fn on_counted(tracked s: &State, tracked visitor: &Visitor, k: Names)
    requires Rule::inv(k, *s), visitor.id() == k.visitors,
    ensures s.waiting.value() > 0,
{
    visitor.agree(&s.visitors);
    vstd::set::lemma_set_contains_len(s.visitors@.dom(), visitor.key());
}

/// It waits no longer.
#[inline(always)]
pub proof fn on_go(tracked s: &mut State, tracked visitor: Visitor, k: Names, before: State) -> (tracked out: Present)
    requires
        Rule::inv(k, before), *old(s) == (State { waiting: old(s).waiting, ..before }), old(s).waiting.id() == k.waiting,
        old(s).waiting.value() == before.waiting.value() - 1, visitor.id() == k.visitors,
    ensures Rule::inv(k, *final(s)), calls(out),
{
    let id = visitor.key();
    let tracked mut visitor = visitor;
    visitor.agree(&s.visitors);
    if s.resting.dom().contains(id) { visitor.disjoint(s.resting.tracked_borrow(id)); }
    assert(s.visitors@.dom().contains(id) && body(before, id));
    vstd::set::lemma_set_contains_len(s.visitors@.dom(), id);
    s.visitors.delete_points_to(visitor);
    let tracked who = s.bodies.tracked_remove(id);
    assert forall|i: int| #[trigger] s.guests@.dom().contains(i) implies body(*s, i) && !s.visitors@.dom().contains(i) by {
        assert(body(before, i));
    }
    assert forall|i: int| #[trigger] s.visitors@.dom().contains(i) implies body(*s, i) by {
        assert(before.visitors@.dom().contains(i) && body(before, i));
    }
    follow(s, before);
    who
}

/// The kernel compared the word and put the thread in the line.
#[inline(always)]
pub proof fn on_rest(tracked s: &mut State, tracked visitor: Visitor, k: Names, before: State)
    requires
        Rule::inv(k, before), *old(s) == (State { queue: old(s).queue, ..before }), visitor.id() == k.visitors,
        before.inside.value() != 0, understood(128),
        old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures Rule::inv(k, *final(s)),
{
    let id = visitor.key();
    let tracked mut visitor = visitor;
    visitor.agree(&s.visitors);
    if s.resting.dom().contains(id) { visitor.disjoint(s.resting.tracked_borrow(id)); }
    s.resting.tracked_insert(id, visitor);
    follow(s, before);
}

/// It is not in the line any more.
#[inline(always)]
pub proof fn on_rise(tracked s: &mut State, k: Names, before: State, end: End) -> (tracked out: Visitor)
    requires
        Rule::inv(k, before), *old(s) == (State { queue: old(s).queue, ..before }), ended(before.queue@, old(s).queue@, end),
        !(end is Out),
    ensures Rule::inv(k, *final(s)), out.id() == k.visitors,
{
    let i = s.resting.dom().choose();
    assert(s.resting.dom().contains(i));
    let tracked out = s.resting.tracked_remove(i);
    follow(s, before);
    out
}

/// Evidence that nobody was inside after a write to the count. The write is not older than
/// what the thread had seen, so all that it knew to be inside have left.
pub tracked struct Empty { ghost place: int }

impl Empty {
    #[inline(always)]
    pub closed spec fn place(self) -> int { self.place }
}

#[inline(always)]
pub proof fn on_empty(tracked s: &mut State, k: Names, place: int) -> (tracked out: Empty)
    requires Rule::inv(k, *old(s)), 0 <= place < log(old(s).inside).len(), log(old(s).inside)[place] == 0,
    ensures Rule::inv(k, *final(s)), out.place() == place,
{
    let ghost before = *s;
    s.zero_reads = s.zero_reads + 1;
    follow(s, before);
    Empty { place }
}

}
