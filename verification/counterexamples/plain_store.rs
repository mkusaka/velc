// One thread stores 1 to x and then sets y, and gives the right to x away with y. The other
// one takes it from there and exchanges x. `taker` proves that it always finds the 1. By
// the orders of `giver` AArch64 lets the store come after the exchange, which finds what
// was there before. So `giver` cannot do its second step with the eyes that it has.
mod plain_store {
use super::*;
use vstd::{invariant::*, resource::ghost_var::*};

pub struct Names { pub x: int, pub y: int, pub taken: Loc }
pub tracked struct Way { pub y: Permission, pub right: Option<Permission>, pub taken: GhostVarAuth<bool> }
pub struct Told;
impl InvariantPredicate<Names, Way> for Told {
    open spec fn inv(k: Names, s: Way) -> bool {
        &&& s.y.id() == k.y && s.taken.id() == k.taken
        &&& s.y.value() == 1 && !s.taken@ ==> s.right is Some && s.right->0.id() == k.x && s.right->0.value() == 1
    }
}

fn giver(x: &AtomicU32, y: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Way, Told>>, Tracked(right): Tracked<Permission>,
    Tracked(eyes): Tracked<Eyes>)
    requires
        inv.constant().x == unsigned::id(x), inv.constant().y == unsigned::id(y), right.id() == unsigned::id(x), moored(eyes),
        eyes.sees(right.id()) >= log(right).len() - 1,
{
    let tracked mut right = right;
    let tracked mut eyes = eyes;
    write(x, 1, FIRST, Tracked(&mut right), Tracked(&mut eyes));
    open_atomic_invariant!(inv => c => {
        let _ = swap(y, 1, SECOND, Tracked(&mut c.y), Tracked(&mut eyes));
        proof { c.right = Some(right); }
    });
}

fn taker(x: &AtomicU32, y: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Way, Told>>, Tracked(mine): Tracked<GhostVar<bool>>,
    Tracked(eyes): Tracked<Eyes>) -> (r: Option<u32>)
    requires
        inv.constant().x == unsigned::id(x), inv.constant().y == unsigned::id(y), mine.id() == inv.constant().taken, !mine@, moored(eyes),
    ensures r is Some ==> r->0 == 1,
{
    let tracked mut mine = mine;
    let tracked mut eyes = eyes;
    let tracked mut got = None;
    let old;
    open_atomic_invariant!(inv => c => {
        old = swap(y, 2, Acquire, Tracked(&mut c.y), Tracked(&mut eyes));
        proof {
            if old == 1 {
                c.taken.agree(&mine);
                c.taken.update(&mut mine, true);
                vstd::modes::tracked_swap(&mut c.right, &mut got);
            }
        }
    });
    if old != 1 {
        return None;
    }
    let tracked mut right = got.tracked_unwrap();
    Some(swap(x, 5, AcqRel, Tracked(&mut right), Tracked(&mut eyes)))
}
}
