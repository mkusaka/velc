// One thread, as `Alone` asks, and two live references to one cell. When this runs
// `first` and `second` are the same memory, which is 2 at the end.
struct Two { x: u32 }
impl Rule for Two { open spec fn good(self) -> bool { true } }
fn two_owners(l: &Locked<Two>, alone: &mut Alone) {
    let mut first = l.enter();
    first.state_mut().x = 1;
    l.restart(alone, Two { x: 0 });
    let mut second = l.enter();
    second.state_mut().x = 2;
    let seen = first.state_mut().x;
    assert(seen == 1);
}
