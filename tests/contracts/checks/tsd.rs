//! hooks: velc-thread crates/velc-thread/src/keys.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    /// The values as the runtime names them.
    fn __velc_tsd_slots() -> *mut c_void;
}

check!(own_slots, 1000, |d| {
    let (i, j) = (d.size(0, 127), d.size(0, 127));
    let (a, b) = (d.size(1, 1 << 40) as *mut u8, d.size(1, 1 << 40) as *mut u8);
    let slots = __velc_tsd_slots().cast::<*mut u8>();
    let before = [place(i).value(), place(j).value()];
    place(j).set_value(b);
    place(i).set_value(a);
    ensure!(slots.add(i).read_volatile() == a && place(i).value() == a);
    if i != j {
        ensure!(slots.add(j).read_volatile() == b && place(j).value() == b);
    }
    place(j).set_value(before[1]);
    place(i).set_value(before[0]);
});

check!(forgotten, 1000, |d| {
    let (i, j) = (d.size(0, 127), d.size(0, 127));
    let (a, b) = (d.size(1, 1 << 40) as *mut u8, d.size(1, 1 << 40) as *mut u8);
    let before = [place(i).value(), place(j).value()];
    place(j).set_value(b);
    place(i).set_value(a);
    forget(i);
    ensure!(place(i).value().is_null() && (i == j || place(j).value() == b));
    place(j).set_value(before[1]);
    place(i).set_value(before[0]);
});
