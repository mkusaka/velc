// Each of two threads loads one word without an acquire and then sets the other one without
// a release. AArch64 lets both loads give 1. `left` and its twin for the other thread, with x and y
// the other way around, prove that this never happens.
// The thread cannot do its second step with the eyes that it has.
mod load_buffering {
use super::*;
use vstd::{invariant::*, resource::ghost_var::*};

pub struct Names { pub x: int, pub y: int, pub a: Loc, pub b: Loc }
/// The words, and what each thread found: -1 before its load.
pub tracked struct Both { pub x: Permission, pub y: Permission, pub a: GhostVarAuth<int>, pub b: GhostVarAuth<int> }
pub struct Never;
pub open spec fn set(p: Permission) -> bool { log(p).len() > 1 }
pub open spec fn plain(p: Permission) -> bool {
    log(p).len() > 0 && log(p)[0] == 0 && forall|i: int| 0 <= i < log(p).len() ==> #[trigger] log(p)[i] == 0 || log(p)[i] == 1
}
impl InvariantPredicate<Names, Both> for Never {
    open spec fn inv(k: Names, s: Both) -> bool {
        &&& s.x.id() == k.x && s.y.id() == k.y && s.a.id() == k.a && s.b.id() == k.b && plain(s.x) && plain(s.y)
        &&& s.a@ == 1 ==> set(s.x)
        &&& s.b@ == 1 ==> set(s.y)
        &&& set(s.y) ==> s.a@ != -1
        &&& set(s.x) ==> s.b@ != -1
        &&& !(s.a@ == 1 && s.b@ == 1)
    }
}

fn left(from: &AtomicU32, to: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Both, Never>>,
    Tracked(mine): Tracked<GhostVar<int>>, Tracked(eyes): Tracked<Eyes>) -> (r: (u32, Tracked<GhostVar<int>>))
    requires
        inv.constant().x == unsigned::id(from), inv.constant().y == unsigned::id(to), mine.id() == inv.constant().a, mine@ == -1, moored(eyes),
    ensures r.1@.id() == mine.id(), r.1@@ == r.0,
{
    let tracked mut mine = mine;
    let tracked mut eyes = eyes;
    let got;
    open_atomic_invariant!(inv => c => {
        let (v, _) = read(from, Relaxed, Tracked(&c.x), Tracked(&mut eyes));
        got = v;
        proof { c.a.agree(&mine); c.a.update(&mut mine, v as int); }
    });
    open_atomic_invariant!(inv => c => {
        let _ = exchange(to, 0, 1, ORDER, Tracked(&mut c.y), Tracked(&mut eyes));
        proof { c.a.agree(&mine); }
    });
    (got, Tracked(mine))
}
}
