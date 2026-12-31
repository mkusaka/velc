use super::*;
use crate::io_model::TP;

#[kani::proof]
fn check_errno_pointer() {
    let mut data = [0i32; 16];
    let base = (&raw mut data).cast::<i32>();
    let expected = unsafe { base.add(13) };
    unsafe { TP = base.cast(); }
    let r = errno_pointer();
    ensures!(errno_pointer);
}

#[kani::proof]
fn check_set_errno() {
    let before: [i32; 16] = kani::any();
    let mut data = before;
    unsafe { TP = (&raw mut data).cast(); }
    let i = kani::any_where(|i: &usize| *i < data.len());
    let error = kani::any();
    set_errno(error);
    ensures!(set_errno);
}
