// A thread knows the first value of x, loads x once more and then sets y. Another one
// sets x after it found y set. `first` proves that its load finds the first value.
// AArch64 lets the load come after the write to y, so it may find what the other thread
// wrote. That the thread knows the value already is no help: it cannot do its second step
// with the eyes that it has.
mod late_load {
use super::*;
use vstd::{invariant::*, resource::ghost_var::*};

pub struct Names { pub x: int, pub y: int, pub loaded: Loc, pub found: Loc }
/// The words, whether the first thread did its load, and whether the second one found y set.
pub tracked struct Both { pub x: Permission, pub y: Permission, pub loaded: GhostVarAuth<bool>, pub found: GhostVarAuth<bool> }
pub struct Turn;
pub open spec fn set(p: Permission) -> bool { log(p).len() > 1 }
impl InvariantPredicate<Names, Both> for Turn {
    open spec fn inv(k: Names, s: Both) -> bool {
        &&& s.x.id() == k.x && s.y.id() == k.y && s.loaded.id() == k.loaded && s.found.id() == k.found
        &&& log(s.x).len() > 0 && log(s.x)[0] == 0 && log(s.y).len() > 0 && log(s.y)[0] == 0
        &&& set(s.y) ==> s.loaded@
        &&& s.found@ ==> set(s.y)
        &&& set(s.x) ==> s.found@
    }
}

fn first(x: &AtomicU32, y: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Both, Turn>>, Tracked(mine): Tracked<GhostVar<bool>>,
    Tracked(eyes): Tracked<Eyes>) -> (r: u32)
    requires
        inv.constant().x == unsigned::id(x), inv.constant().y == unsigned::id(y), mine.id() == inv.constant().loaded, !mine@,
        moored(eyes), eyes.sees(unsigned::id(x)) >= 0,
    ensures r == 0,
{
    let tracked mut mine = mine;
    let tracked mut eyes = eyes;
    let got;
    open_atomic_invariant!(inv => c => {
        let (value, _) = read(x, Relaxed, Tracked(&c.x), Tracked(&mut eyes));
        got = value;
        proof { c.loaded.agree(&mine); c.loaded.update(&mut mine, true); }
    });
    open_atomic_invariant!(inv => c => {
        let _ = exchange(y, 0, 1, Acquire, Tracked(&mut c.y), Tracked(&mut eyes));
        proof { c.loaded.agree(&mine); }
    });
    got
}

fn second(x: &AtomicU32, y: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Both, Turn>>, Tracked(mine): Tracked<GhostVar<bool>>,
    Tracked(eyes): Tracked<Eyes>)
    requires
        inv.constant().x == unsigned::id(x), inv.constant().y == unsigned::id(y), mine.id() == inv.constant().found, !mine@, moored(eyes),
{
    let tracked mut mine = mine;
    let tracked mut eyes = eyes;
    let got;
    open_atomic_invariant!(inv => c => {
        let (value, Ghost(place)) = read(y, Acquire, Tracked(&c.y), Tracked(&mut eyes));
        got = value;
        proof {
            c.found.agree(&mine);
            if value != 0 { assert(place > 0); c.found.update(&mut mine, true); }
        }
    });
    if got != 0 {
        open_atomic_invariant!(inv => c => {
            let _ = swap(x, 1, Release, Tracked(&mut c.x), Tracked(&mut eyes));
            proof { c.found.agree(&mine); }
        });
    }
}
}
