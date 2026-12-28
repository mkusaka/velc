//! Counts that threads hold parts of, as ghost state.
//!
//! One invariant has the totals (`Book`); a thread has a `Share` of them, for
//! example one wakeup that it still owes. Shares cannot be copied, and their
//! sum never exceeds the totals.
use vstd::{
    prelude::*,
    resource::{
        Loc,
        algebra::ResourceAlgebra,
        pcm::{PCM, Resource},
        relations::*,
    },
};

verus! {

pub ghost struct Counts {
    /// Wakeups still owed, for one thread or for all.
    pub one: nat,
    pub all: nat,
    /// Threads that were woken and did not look at the word since.
    pub awake: nat,
    /// Tokens added and taken.
    pub posted: nat,
    pub taken: nat,
    /// Owners of a lock; those that share one, and one that has it alone.
    pub held: nat,
    pub sole: nat,
    /// Threads that announced themselves in a second word and do not sleep.
    pub up: nat,
    /// The owner knows that no thread did so.
    pub sure: nat,
}

#[inline(always)]
pub open spec fn nothing() -> Counts { Counts { one: 0, all: 0, awake: 0, posted: 0, taken: 0, held: 0, sole: 0, up: 0, sure: 0 } }

#[inline(always)]
pub open spec fn sum(a: Counts, b: Counts) -> Counts {
    Counts { one: a.one + b.one, all: a.all + b.all, awake: a.awake + b.awake,
        posted: a.posted + b.posted, taken: a.taken + b.taken, held: a.held + b.held, sole: a.sole + b.sole,
        up: a.up + b.up, sure: a.sure + b.sure }
}

#[inline(always)]
pub open spec fn within(a: Counts, b: Counts) -> bool {
    a.one <= b.one && a.all <= b.all && a.awake <= b.awake && a.posted <= b.posted && a.taken <= b.taken
        && a.held <= b.held && a.sole <= b.sole
        && a.up <= b.up && a.sure <= b.sure
}

/// `Book` has the totals, in one place only, and `Share` a part of them.
///
/// It is generic because Verus makes a function for each field of an enum that a crate exports.
/// Of a generic one that nobody uses at run time nothing is left in the object.
pub ghost enum Entry<C = Counts> { Share(C), Book(C, C), Clash }

// Erased methods of traits are marked inline: a compiler would otherwise emit
// them, although nothing can call them.
impl ResourceAlgebra for Entry {
    #[inline(always)]
    open spec fn valid(self) -> bool {
        match self {
            Entry::Share(_) => true,
            Entry::Book(total, share) => within(share, total),
            Entry::Clash => false,
        }
    }
    #[inline(always)]
    open spec fn op(a: Self, b: Self) -> Self {
        match (a, b) {
            (Entry::Share(x), Entry::Share(y)) => Entry::Share(sum(x, y)),
            (Entry::Book(t, x), Entry::Share(y)) => Entry::Book(t, sum(x, y)),
            (Entry::Share(x), Entry::Book(t, y)) => Entry::Book(t, sum(x, y)),
            _ => Entry::Clash,
        }
    }
    #[inline(always)]
    proof fn associative(a: Self, b: Self, c: Self) {}
    #[inline(always)]
    proof fn commutative(a: Self, b: Self) {}
    #[inline(always)]
    proof fn valid_op(a: Self, b: Self) {}
}

impl PCM for Entry {
    #[inline(always)]
    open spec fn unit() -> Self { Entry::Share(nothing()) }
    #[inline(always)]
    proof fn op_unit(self) {}
    #[inline(always)]
    proof fn unit_valid() {}
}

pub type Book = Resource<Entry>;

/// The book as an invariant keeps it.
#[inline(always)]
pub open spec fn kept(book: Book, at: Loc) -> bool {
    &&& book.loc() == at
    &&& book.value() matches Entry::Book(_, share) && share == nothing()
}

#[inline(always)]
pub open spec fn totals(book: Book) -> Counts { book.value()->Book_0 }

/// A part of the totals. It keeps its `id` while it changes, and outside of this
/// file no other share can be shown to have the same one. So a function that
/// promises to return the share of the caller, and says what is in it, cannot
/// drop a debt by going on with an empty share.
pub tracked struct Share { r: Resource<Entry>, ghost id: int }

impl Share {
    #[inline(always)]
    pub closed spec fn id(self) -> int { self.id }

    #[inline(always)]
    pub closed spec fn has(self, at: Loc, c: Counts) -> bool {
        self.r.loc() == at && self.r.value() == Entry::Share(c)
    }
}

#[inline(always)]
pub proof fn no_share(at: Loc) -> (tracked out: Share)
    ensures out.has(at, nothing()),
{
    Share { r: Resource::create_unit(at), id: arbitrary() }
}

#[inline(always)]
pub proof fn new_book() -> (tracked out: Book)
    ensures kept(out, out.loc()), totals(out) == nothing(),
{
    Resource::alloc(Entry::Book(nothing(), nothing()))
}

/// Changes the totals and a share by the same amount.
#[inline(always)]
pub proof fn settle(tracked book: &mut Book, tracked share: Share, at: Loc, held: Counts, total: Counts, new: Counts)
    -> (tracked out: Share)
    requires
        kept(*old(book), at),
        share.has(at, held),
        within(held, totals(*old(book))) ==> sum(total, held) == sum(totals(*old(book)), new),
    ensures
        out.id() == share.id(), out.has(at, new),
        within(held, totals(*old(book))),
        kept(*final(book), at),
        totals(*final(book)) == total,
{
    let t = totals(*book);
    let ghost id = share.id;
    let tracked mut mine = Resource::alloc(Entry::unit());
    vstd::modes::tracked_swap(book, &mut mine);
    let tracked whole = mine.join(share.r);
    whole.validate();
    assert(whole.value() == Entry::Book(t, held));
    let goal = Entry::Book(total, new);
    assert(frame_preserving_update(whole.value(), goal)) by {
        assert forall|c: Entry| #![trigger Entry::op(whole.value(), c)]
            Entry::op(whole.value(), c).valid() implies Entry::op(goal, c).valid() by {}
    }
    let tracked whole = whole.update(goal);
    assert(sum(nothing(), new) == new);
    let tracked (left, right) = whole.split(Entry::Book(total, nothing()), Entry::Share(new));
    let tracked mut left = left;
    vstd::modes::tracked_swap(book, &mut left);
    Share { r: right, id }
}

}
