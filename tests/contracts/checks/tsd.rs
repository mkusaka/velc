//! hooks: tsd crates/velc-tsd/src/standalone.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    /// The slots as the runtime names them.
    fn __velc_tsd_slots() -> *mut c_void;
}

check!(own_slots, 1000, |d| {
    let (i, j) = (d.size(0, 127), d.size(0, 127));
    let (g, h) = (d.size(1, 1 << 40), d.size(1, 1 << 40));
    let (a, b) = ((g | 1 << 50) as *mut u8, (h | 1 << 51) as *mut u8);
    let slots = __velc_tsd_slots().cast::<[usize; 2]>();
    let before = [place(i).empty(), place(j).empty()];
    place(i).set_generation(g);
    place(i).set_value(a);
    ensure!(slots.add(i).read_volatile() == [g, a.addr()]);
    if i != j {
        ensure!(slots.add(j).read_volatile() == [0, 0]);
        place(j).set_value(b);
        place(j).set_generation(h);
        ensure!(place(j).generation() == h && place(j).value() == b);
    }
    ensure!(place(i).generation() == g && place(i).value() == a);
    ensure!(place(i).empty() == (g, a) && place(i).empty() == (0, core::ptr::null_mut()));
    for (k, (g, v)) in [(j, before[1]), (i, before[0])] {
        place(k).set_generation(g);
        place(k).set_value(v);
    }
});

check!(owners, 1000, |d| {
    let (i, j) = (d.size(0, 127), d.size(0, 127));
    let before = (owner(i), owner(j));
    let g = d.size(0, usize::MAX);
    set_owner(j, 7);
    set_owner(i, g);
    ensure!(owner(i) == g && (i == j || owner(j) == 7));
    set_owner(j, before.1);
    set_owner(i, before.0);
});
