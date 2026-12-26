//! Exported functions that are one system call: for all arguments and all
//! answers of the kernel, the AArch64 number, every argument register that the
//! call has, the result and `errno` are those of musl 1.2.6.
//!
//! A row is `KIND NAME(ARGUMENTS) => SYSCALL [REGISTERS];`. KIND is `call`,
//! `point` for a cancellation point, or `plain` if the call cannot fail and its
//! answer is the result. For `status`, `status_point` and `error` the kernel answers zero or an
//! error, which is the result of an `error` row itself.
#![allow(dead_code)]

/// What a C prototype turns into a register: integers keep their sign.
pub trait Argument: Copy {
    fn free() -> Self;
    fn register(self) -> usize;
}
macro_rules! integers {
    ($($t:ty)*) => {$(impl Argument for $t {
        fn free() -> Self { kani::any() }
        fn register(self) -> usize { self as usize }
    })*};
}
integers!(i16 i32 u32 i64 u64 isize usize);
impl<T> Argument for *const T {
    fn free() -> Self {
        core::ptr::without_provenance(kani::any())
    }
    fn register(self) -> usize {
        self.addr()
    }
}
impl<T> Argument for *mut T {
    fn free() -> Self {
        core::ptr::without_provenance_mut(kani::any())
    }
    fn register(self) -> usize {
        self.addr()
    }
}

const MOST: usize = 4;
pub static mut CALLS: [[usize; 7]; MOST] = [[0; 7]; MOST];
pub static mut ANSWERS: [usize; MOST] = [0; MOST];
pub static mut COUNT: usize = 0;
pub static mut POINTS: usize = 0;
pub static mut ERRNO: i32 = 0;

/// In place of the `svc` instruction.
pub unsafe fn kernel(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        assert!(COUNT < MOST);
        let answer = kani::any();
        CALLS[COUNT] = [n, a, b, c, d, e, f];
        ANSWERS[COUNT] = answer;
        COUNT += 1;
        answer
    }
}
pub unsafe extern "C" fn errno() -> *mut i32 {
    &raw mut ERRNO
}
pub fn errno_pointer() -> *mut i32 {
    &raw mut ERRNO
}
/// The gate of `velc-cancel`, for a thread that nobody cancels.
macro_rules! point {
    ($syscall:path) => {
        unsafe extern "C" fn point(
            n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize,
        ) -> usize {
            unsafe {
                calls::POINTS += 1;
                $syscall(n, a, b, c, d, e, f)
            }
        }
    };
}

pub fn failed(answer: usize) -> bool {
    answer > usize::MAX - 4095
}
/// Checks the call and gives the result that C has to see.
pub fn one_call(kind: &str, number: usize, registers: &[usize], before: i32) -> usize {
    unsafe {
        assert!(COUNT == 1 && CALLS[0][0] == number);
        assert!(POINTS == if kind.as_bytes()[1] == b'o' || kind.len() == 12 { 1 } else { 0 });
        let mut at = 0;
        while at < registers.len() {
            assert!(CALLS[0][at + 1] == registers[at]);
            at += 1;
        }
        let answer = ANSWERS[0];
        if kind.as_bytes()[1] == b'r' || kind.as_bytes()[1] == b't' {
            kani::assume(answer == 0 || failed(answer));
        }
        if kind.as_bytes()[1] == b'r' {
            assert!(ERRNO == before);
            return answer.wrapping_neg();
        }
        if kind.as_bytes()[1] != b'l' && failed(answer) {
            assert!(ERRNO as usize == answer.wrapping_neg());
            usize::MAX
        } else {
            assert!(ERRNO == before);
            answer
        }
    }
}

macro_rules! calls {
    ($harness:ident, $native:path, $errno:path $(, $point:path)?: $($kind:ident $name:ident($($arg:ident),*) => $number:ident [$($register:expr),*];)*) => {
        #[kani::proof]
        #[kani::unwind(8)]
        #[kani::stub($native, calls::kernel)]
        #[kani::stub($errno, calls::errno)]
        $(#[kani::stub($point, point)])?
        #[allow(unused_unsafe, unused_assignments)]
        fn $harness() {
            #[allow(unused_imports)]
            use calls::Argument;
            let (chosen, before): (usize, i32) = (kani::any(), kani::any());
            unsafe { calls::ERRNO = before };
            let mut row = 0;
            $(
                if chosen == row {
                    $(let $arg = Argument::free();)*
                    let result = unsafe { $name($($arg),*) };
                    let registers = [$(Argument::register($register)),*];
                    let want = calls::one_call(stringify!($kind), numbers::$number, &registers, before);
                    assert!(result == want as _);
                    return;
                }
                row += 1;
            )*
        }
    };
}
