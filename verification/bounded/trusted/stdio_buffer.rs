use super::*;

const CAP: usize = 4;

fn region() -> (usize, usize) {
    let k = kani::any_where(|i: &usize| *i <= CAP);
    let n = kani::any_where(|n: &usize| *n <= CAP - k);
    (k, n)
}

fn index() -> usize {
    kani::any_where(|i: &usize| *i < CAP)
}

#[kani::proof]
#[kani::unwind(6)]
fn check_copy() {
    let from_before: [u8; CAP] = kani::any();
    let mut from = from_before;
    let old: [u8; CAP] = kani::any();
    let mut to = old;
    let (k, n) = region();
    let j = kani::any_where(|i: &usize| *i <= CAP - n);
    let i = index();
    unsafe { copy(from.as_mut_ptr().add(j), to.as_mut_ptr().add(k), n, Tracked::assume_new(), Tracked::assume_new()) };
    ensures!(copy);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_copy_within() {
    let old: [u8; CAP] = kani::any();
    let mut to = old;
    let (k, n) = region();
    let j = kani::any_where(|i: &usize| *i <= CAP - n);
    let i = index();
    let base = to.as_mut_ptr();
    unsafe { copy_within(base.add(j), base.add(k), n, Tracked::assume_new(), Tracked::assume_new()) };
    ensures!(copy_within);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_zero() {
    let old: [u8; CAP] = kani::any();
    let mut to = old;
    let (k, n) = region();
    let i = index();
    unsafe { zero(to.as_mut_ptr().add(k), n, Tracked::assume_new()) };
    ensures!(zero);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_lent() {
    let before: [u8; CAP] = kani::any();
    let mut bytes = before;
    let (k, n) = region();
    let r = lent(unsafe { bytes.as_mut_ptr().add(k) }, n, Tracked::assume_new());
    ensures!(lent);
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Io {
    fd: i32,
    count: i32,
    parts: [(*mut u8, usize); 2],
}

impl Io {
    fn one(fd: i32, data: *mut u8, len: usize) -> Self {
        Self { fd, count: 1, parts: [(data, len), (ptr::null_mut(), 0)] }
    }

    fn two(fd: i32, first: *mut u8, n: usize, second: *mut u8, m: usize) -> Self {
        Self { fd, count: 2, parts: [(first, n), (second, m)] }
    }

    unsafe fn vectors(fd: i32, vec: *const Vector, count: i32) -> Self {
        let mut call = Self { fd, count, parts: [(ptr::null_mut(), 0); 2] };
        for i in 0..count.clamp(0, 2) as usize {
            let part = unsafe { &*vec.add(i) };
            call.parts[i] = (part.data, part.len);
        }
        call
    }
}

static mut CALL: Io = Io { fd: 0, count: 0, parts: [(ptr::null_mut(), 0); 2] };
static mut REPLY: isize = -1;
static mut PAYLOAD: [u8; 8] = [0; 8];
static mut OFFERED: [u8; 8] = [0; 8];

unsafe fn deliver(call: Io) -> isize {
    unsafe {
        CALL = call;
        if REPLY < 0 { return REPLY; }
        let payload = (&raw const PAYLOAD).cast::<u8>();
        let mut written = 0;
        for (at, len) in call.parts {
            let take = len.min(REPLY as usize - written);
            if take != 0 { ptr::copy_nonoverlapping(payload.add(written), at, take); }
            written += take;
        }
        written as isize
    }
}

unsafe extern "C" fn read_model(fd: i32, to: *mut c_void, n: usize) -> isize {
    unsafe { deliver(Io::one(fd, to.cast(), n)) }
}

unsafe extern "C" fn readv_model(fd: i32, vec: *const Vector, count: i32) -> isize {
    unsafe { deliver(Io::vectors(fd, vec, count)) }
}

unsafe extern "C" fn writev_model(fd: i32, vec: *const Vector, count: i32) -> isize {
    unsafe {
        let call = Io::vectors(fd, vec, count);
        CALL = call;
        let mut start = 0;
        for (at, len) in call.parts {
            if len != 0 { ptr::copy_nonoverlapping(at, (&raw mut OFFERED).cast::<u8>().add(start), len); }
            start += len;
        }
        REPLY
    }
}

fn reply(total: usize) -> isize {
    kani::any_where(|r: &isize| (-1..=total as isize).contains(r))
}

#[kani::proof]
#[kani::unwind(10)]
#[kani::stub(crate::buffer::read, read_model)]
fn check_kernel_read() {
    let (old, payload): ([u8; CAP], [u8; 8]) = kani::any();
    let mut to = old;
    let (k, n) = region();
    let i = index();
    let fd = kani::any();
    let expected = reply(n);
    unsafe { REPLY = expected; PAYLOAD = payload; }
    let at = unsafe { to.as_mut_ptr().add(k) };
    let (r, _) = unsafe { kernel_read(fd, at, n, Tracked::assume_new()) };
    let recorded = unsafe { CALL };
    let written = expected.max(0) as usize;
    ensures!(kernel_read);
}

#[kani::proof]
#[kani::unwind(10)]
#[kani::stub(crate::buffer::readv, readv_model)]
fn check_kernel_readv() {
    let (old_a, old_b, payload): ([u8; CAP], [u8; CAP], [u8; 8]) = kani::any();
    let (mut a, mut b) = (old_a, old_b);
    let (k, n) = region();
    let (l, m) = region();
    let i = index();
    let fd = kani::any();
    let expected = reply(n + m);
    unsafe { REPLY = expected; PAYLOAD = payload; }
    let first = unsafe { a.as_mut_ptr().add(k) };
    let second = unsafe { b.as_mut_ptr().add(l) };
    let (r, _) = unsafe { kernel_readv(fd, first, n, second, m, Tracked::assume_new(), Tracked::assume_new()) };
    let recorded = unsafe { CALL };
    let written = expected.max(0) as usize;
    ensures!(kernel_readv);
}

#[kani::proof]
#[kani::unwind(10)]
#[kani::stub(crate::buffer::writev, writev_model)]
fn check_kernel_writev() {
    let (old_a, old_b): ([u8; CAP], [u8; CAP]) = kani::any();
    let (mut a, mut b) = (old_a, old_b);
    let both = kani::any();
    let (k, span) = region();
    let n = if both { span } else { 0 };
    let (l, m) = region();
    let i = kani::any_where(|i: &usize| *i < 8);
    let fd = kani::any();
    let expected = reply(n + m);
    unsafe { REPLY = expected; }
    let first = unsafe { a.as_mut_ptr().add(k) };
    let second = unsafe { b.as_mut_ptr().add(l) };
    let r = unsafe {
        kernel_writev(fd, both, first, n, second, m, Tracked::assume_new(), Tracked::assume_new(), Ghost::assume_new())
    };
    let (recorded, offered) = unsafe { (CALL, OFFERED) };
    ensures!(kernel_writev);
}
