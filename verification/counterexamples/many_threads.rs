// More threads than there are: 2^30 tokens of a thread, each with a number of its own out
// of 2^30 - 1. Nothing here is `unsafe`, and no promise is broken.
#[verifier::loop_isolation(false)]
fn too_many(h: &Head, m: &Mutex)
    requires m.kind & 128 != 0,
    ensures false,
{
    let tracked mut all = Map::<int, super::seen::Present>::tracked_empty();
    proof { broadcast use vstd::set_lib::range_set_properties; }
    let mut i = 0u32;
    while i < 0x4000_0000
        invariant
            i <= 0x4000_0000, all.dom().len() == i,
            forall|k: int| #[trigger] all.dom().contains(k) ==> super::seen::present(all[k]) && all[k].key() == k,
        decreases 0x4000_0000 - i,
    {
        let guest = announce(h, m, true, Ghost(true));
        let Tracked(who) = vm::leave(guest.unwrap());
        proof {
            let tracked mut who = who;
            if all.dom().contains(who.key()) { who.disjoint(all.tracked_borrow(who.key())); }
            all.tracked_insert(who.key(), who);
        }
        i += 1;
    }
    proof {
        broadcast use vstd::set_lib::range_set_properties;
        let range = vstd::set::Set::<int>::range(1, 0x4000_0000);
        assert forall|k: int| #[trigger] all.dom().contains(k) implies range.contains(k) by {
            assert(super::seen::present(all[k]));
        }
        vstd::set_lib::lemma_len_subset(all.dom(), range);
    }
}
