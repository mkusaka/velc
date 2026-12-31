//! The lock word exported by the catalog unit, and its erased default-domain slot.
use velc_lock::{
    pocket::{Pocket, Ticket},
    sleeping::{Key, Lock},
};
use vstd::prelude::*;
use vstd::raw_ptr::Provenance;

verus! {

#[allow(dead_code)]
pub tracked struct DomainContents {
    pub ghost pointer: Option<(usize, Provenance)>,
    pub ghost bytes: Seq<u8>,
}

#[inline(always)]
pub open spec fn domain_valid(s: DomainContents) -> bool {
    match s.pointer {
        None => s.bytes.len() == 0,
        Some(p) => p.0 != 0 && 0 < s.bytes.len() <= 256 && s.bytes.last() == 0,
    }
}

#[repr(C)]
pub struct DomainGate {
    word: Lock,
    #[allow(dead_code)]
    pocket: Tracked<Pocket<DomainContents>>,
}

impl DomainGate {
    #[verifier::type_invariant]
    spec fn initialized(self) -> bool {
        self.word.storage_slot() == Some(self.pocket@.pocket_name())
            && self.pocket@.pocket_rule() == (|s: DomainContents| domain_valid(s))
    }

    #[allow(clippy::new_without_default)]
    #[inline(always)]
    pub const fn new() -> Self {
        let tracked initial = DomainContents { pointer: None, bytes: Seq::empty() };
        let tracked (pocket, slot) = Pocket::new(|s: DomainContents| domain_valid(s), initial);
        Self { word: Lock::with_storage(Tracked(slot)), pocket: Tracked(pocket) }
    }

    #[inline(always)]
    pub closed spec fn domain_ticket_name(self) -> vstd::resource::Loc { self.pocket@.pocket_name() }
    #[inline(always)]
    pub closed spec fn domain_word(&self) -> &Lock { &self.word }

    #[inline(always)]
    pub fn lock_word(&self) -> (r: &Lock)
        ensures r == self.domain_word(),
    {
        &self.word
    }

    #[inline(always)]
    pub fn take(&self, key: &mut Key) -> (r: Tracked<Ticket<DomainContents>>)
        requires old(key).opens(self.domain_word()), old(key).slot_ready(),
        ensures final(key).opens(self.domain_word()), !final(key).slot_ready(), r@.ticket_name() == self.domain_ticket_name(), domain_valid(r@.stored_right()),
    {
        proof { use_type_invariant(self); }
        key.take_storage::<DomainContents>(Ghost(&self.word), Tracked(self.pocket.borrow()))
    }

    #[inline(always)]
    pub fn put(&self, key: &mut Key, Tracked(ticket): Tracked<Ticket<DomainContents>>)
        requires old(key).opens(self.domain_word()), !old(key).slot_ready(), ticket.ticket_name() == self.domain_ticket_name(), domain_valid(ticket.stored_right()),
        ensures final(key).opens(self.domain_word()), final(key).slot_ready(),
    {
        proof { use_type_invariant(self); }
        key.put_storage::<DomainContents>(Ghost(&self.word), Tracked(self.pocket.borrow()), Tracked(ticket));
    }
}

}

const _: () = {
    assert!(core::mem::offset_of!(DomainGate, word) == 0);
    assert!(size_of::<DomainGate>() == size_of::<Lock>());
    assert!(align_of::<DomainGate>() == align_of::<Lock>());
};
