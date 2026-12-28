// One thread changes x and then sets y. Another one that finds y set asks the kernel to sleep
// while x has its first value. `sleeper` proves that it never sleeps. By the orders of
// `setter` AArch64 lets the store to x come after the one to y, although the load of the same
// exchange came before: the kernel finds the first value, and the thread sleeps. So
// `setter` cannot do one of its steps with these orders, or, if the first value is 0,
// `sleeper` cannot ask.
mod late_sleep {
use super::{*, seen::*, proof::word::*};
use vstd::{invariant::*, resource::{Loc, ghost_var::*}};

pub struct Names { pub x: int, pub y: int, pub found: Loc, pub done: Loc }
/// The words, the line of the kernel for x, whether x is changed and whether y was found set.
pub tracked struct Both { pub x: Permission, pub y: Permission, pub line: Queue, pub done: GhostVarAuth<bool>, pub found: GhostVarAuth<bool> }
pub struct Awake;
pub open spec fn set(p: Permission) -> bool { log(p).len() > 1 }
impl InvariantPredicate<Names, Both> for Awake {
    open spec fn inv(k: Names, s: Both) -> bool {
        &&& s.x.id() == k.x && s.y.id() == k.y && s.done.id() == k.done && s.found.id() == k.found
        &&& s.line@.at == k.x && s.line@.flag == 128 && s.line@.asleep == 0 && s.line@.woken == 0
        &&& s.x.value() == if s.done@ { 1int } else { BEFORE }
        &&& set(s.y) ==> s.done@
        &&& log(s.y).len() > 0 && log(s.y)[0] == 0
        &&& s.found@ ==> set(s.y)
    }
}

fn setter(x: &AtomicU32, y: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Both, Awake>>, Tracked(mine): Tracked<GhostVar<bool>>,
    Tracked(eyes): Tracked<Eyes>)
    requires
        inv.constant().x == unsigned::id(x), inv.constant().y == unsigned::id(y), mine.id() == inv.constant().done, !mine@, moored(eyes),
{
    let tracked mut mine = mine;
    let tracked mut eyes = eyes;
    let first;
    open_atomic_invariant!(inv => c => {
        first = exchange(x, BEFORE, 1, FIRST, Tracked(&mut c.x), Tracked(&mut eyes));
        proof {
            c.done.agree(&mine);
            if first is Ok { c.done.update(&mut mine, true); }
        }
    });
    if first.is_ok() {
        open_atomic_invariant!(inv => c => {
            let _ = exchange(y, 0, 1, SECOND, Tracked(&mut c.y), Tracked(&mut eyes));
            proof { c.done.agree(&mine); }
        });
    }
}

#[verifier::loop_isolation(false)]
fn sleeper(x: &AtomicU32, y: &AtomicU32, Tracked(inv): Tracked<&AtomicInvariant<Names, Both, Awake>>, Tracked(mine): Tracked<GhostVar<bool>>,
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
    if got == 0 {
        return;
    }
    let tracked mut seat = Some(ticket());
    let ghost id = seat->0.id();
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let _ = kernel_wait(x, 128, BEFORE, core::ptr::null::<u8>(), Ghost(id)) atomically loop |update|
        invariant seat is Some, seat->0.id() == id, !seat->0.inside(), mine.id() == inv.constant().found, mine@,
    {
        open_atomic_invariant!(credit => inv => c => {
            c.found.agree(&mine);
            let tracked next = update((c.x, c.line, seat.tracked_take()));
            match next {
                Ok((word, line, end)) => { c.x = word; c.line = line; assert(end@ is Out); }
                // The thread would sleep.
                Err((word, line, _, _)) => { c.x = word; c.line = line; assert(false); }
            }
        });
        break;
    };
}
}
