//! Local results at the syscall and thread-register boundaries.
pub(crate) static mut SEEN: (usize, usize, [usize; 6]) = (0, 0, [0; 6]);
pub(crate) static mut REPLY: usize = 0;
pub(crate) static mut RECORD: [u32; 16] = [0; 16];

#[repr(C, align(4096))]
struct Pages([u8; 8192]);

static mut A: Pages = Pages([0; 8192]);
static mut B: Pages = Pages([0; 8192]);

pub(crate) fn pages() -> (*mut u8, *mut u8) {
    ((&raw mut A).cast(), (&raw mut B).cast())
}

pub(crate) fn tp() -> *mut u8 {
    (&raw mut RECORD).cast()
}

pub(crate) fn syscall(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        SEEN = (SEEN.0 + 1, n, [a, b, c, d, e, f]);
        REPLY
    }
}

pub(crate) fn wrong_syscall(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    syscall(n ^ 1, a, b, c, d, e, f)
}
