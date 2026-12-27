//! hooks: jump crates/velc-jump/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(jump_mask, 5000, |d| {
    let jb = d.place(0, BUFFER_BYTES, 8);
    ensure!(mask_address(jb, AUX_OFFSET) == jb as usize + offset_of!(JumpBuf, aux));
    // Any signals but the alarm that ends an endless case; the kernel never blocks KILL and STOP.
    let fixed = 1 << 8 | 1 << 18;
    let set = d.place(0, 8, 8).cast::<u64>();
    let got = d.place(1, 8, 8).cast::<u64>();
    let wanted = d.number() & !(1 << 13);
    set.write(wanted);
    kernel_mask(set as usize, 0);
    d.remember();
    kernel_mask(0, got as usize);
    ensure!(got.read() == wanted & !fixed && d.kept(got.cast(), 8));
    set.write(0);
    kernel_mask(set as usize, 0);
});
