use super::*;
use crate::io_model::{CALL, REPLY};

#[kani::proof]
fn check_open_call() {
    let mut before: [u8; 4] = kani::any();
    let len = kani::any_where(|i: &usize| *i < 4);
    before[len] = 0;
    kani::assume((len < 1 || before[0] != 0) && (len < 2 || before[1] != 0) && (len < 3 || before[2] != 0));
    let data = before;
    let p = data.as_ptr().cast::<c_char>();
    let flags = kani::any();
    let mode = kani::any();
    let plan = checks::OpenArgs { nr: 2, a: kani::any(), b: flags, c: mode, d: kani::any() };
    let args = [p.addr(), flags, mode, 0, 0, 0];
    let j = kani::any_where(|j: &usize| *j < args.len());
    let i = kani::any_where(|i: &usize| *i < data.len());
    let reply = kani::any();
    unsafe { REPLY = reply; }
    let r = unsafe { open_call(p, &plan) };
    let seen = unsafe { CALL };
    ensures!(open_call);
}

#[kani::proof]
fn check_close_on_exec() {
    let fd = kani::any();
    unsafe { REPLY = kani::any(); }
    close_on_exec(fd);
    let seen = unsafe { CALL };
    ensures!(close_on_exec);
}
