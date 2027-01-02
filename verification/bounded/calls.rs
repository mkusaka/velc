//! Exported functions that are one system call: for all arguments and all
//! answers of the kernel, the native number, every argument register that the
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
/// Whether each call was a cancellation point, and whether the next one is.
pub static mut POINT: [bool; MOST] = [false; MOST];
pub static mut NEXT: bool = false;
pub static mut ERRNO: i32 = 0;
static mut RAW_ERRNO: (bool, i32) = (false, 0);

/// For adapters whose raw gates do not translate an error until the final reply.
pub fn frame_raw_errno(before: i32) {
    unsafe {
        ERRNO = before;
        RAW_ERRNO = (true, before);
    }
}

/// In place of the `svc` or `syscall` instruction.
pub unsafe fn kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let (check, before) = RAW_ERRNO;
        if check {
            kani::assert(ERRNO == before, "raw delegate sees the incoming errno");
        }
        let answer: usize = kani::any();
        if SHORT {
            kani::assume(COUNT < MOST && (answer <= i32::MAX as usize || failed(answer)));
        }
        assert!(COUNT < MOST);
        CALLS[COUNT] = [n, a, b, c, d, e, f];
        ANSWERS[COUNT] = answer;
        POINT[COUNT] = NEXT;
        NEXT = false;
        COUNT += 1;
        answer
    }
}
// These leaves in the x86-64 build contain only the instruction. The shorter
// signatures omit the trailing registers that musl's syscall does not use.
#[cfg(target_arch = "x86_64")]
pub fn words2(n: usize, a: usize, b: usize) -> usize {
    unsafe { kernel(n, a, b, 0, 0, 0, 0) }
}
#[cfg(target_arch = "x86_64")]
pub fn words3(n: usize, a: usize, b: usize, c: usize) -> usize {
    unsafe { kernel(n, a, b, c, 0, 0, 0) }
}
#[cfg(target_arch = "x86_64")]
pub fn words4(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { kernel(n, a, b, c, d, 0, 0) }
}
#[cfg(target_arch = "x86_64")]
pub fn words5(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    unsafe { kernel(n, a, b, c, d, e, 0) }
}
#[cfg(target_arch = "x86_64")]
pub fn words6(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe { kernel(n, a, b, c, d, e, f) }
}
#[cfg(target_arch = "x86_64")]
pub fn array6(n: usize, [a, b, c, d, e, f]: [usize; 6]) -> usize {
    unsafe { kernel(n, a, b, c, d, e, f) }
}
#[cfg(target_arch = "x86_64")]
pub fn u64_words5(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
    words5(
        n as usize, a as usize, b as usize, c as usize, d as usize, e as usize,
    ) as u64
}
#[cfg(target_arch = "x86_64")]
pub fn u64_words6(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> u64 {
    words6(
        n as usize, a as usize, b as usize, c as usize, d as usize, e as usize, f as usize,
    ) as u64
}

pub unsafe extern "C" fn errno() -> *mut i32 {
    &raw mut ERRNO
}
pub fn errno_pointer() -> *mut i32 {
    &raw mut ERRNO
}

/// Model a libc delegate that sets a Linux errno only on failure.
pub fn possible_errno() -> Option<i32> {
    let error = i32::from(kani::any::<u16>() & 4095);
    (error != 0).then_some(error)
}
/// The gate of `velc_thread::cancel`, for a thread that nobody cancels.
macro_rules! point {
    ($syscall:path) => {
        unsafe fn point(
            n: usize,
            a: usize,
            b: usize,
            c: usize,
            d: usize,
            e: usize,
            f: usize,
        ) -> usize {
            unsafe {
                calls::POINTS += 1;
                calls::NEXT = true;
                $syscall(n, a, b, c, d, e, f)
            }
        }
    };
}

pub fn failed(answer: usize) -> bool {
    answer > usize::MAX - 4095
}
/// The statement of musl, which gets the answers that the function under test
/// got, and has to make the same calls. It keeps its own `errno`.
pub struct Musl {
    at: usize,
    errno: i32,
}
impl Musl {
    fn step(&mut self, point: bool, number: usize, words: &[usize]) -> isize {
        unsafe {
            assert!(self.at < COUNT);
            assert!(CALLS[self.at][0] == number);
            assert!(POINT[self.at] == point);
            let mut i = 0;
            while i < words.len() {
                assert!(CALLS[self.at][i + 1] == words[i]);
                i += 1;
            }
            self.at += 1;
            ANSWERS[self.at - 1] as isize
        }
    }
    /// `__syscall`
    pub fn call(&mut self, number: usize, words: &[usize]) -> isize {
        self.step(false, number, words)
    }
    /// `__syscall_cp`
    pub fn point(&mut self, number: usize, words: &[usize]) -> isize {
        self.step(true, number, words)
    }
    /// `__syscall_ret`
    pub fn ret(&mut self, answer: isize) -> isize {
        if failed(answer as usize) {
            self.errno = -answer as i32;
            return -1;
        }
        answer
    }
}
/// For a `flows!` harness: the kernel answers an `int` or an error, and a loop
/// that needs more than MOST calls is left out.
pub static mut SHORT: bool = false;
pub static mut BEFORE: i32 = 0;
pub fn start() {
    unsafe {
        SHORT = true;
        BEFORE = kani::any();
        ERRNO = BEFORE;
    }
}
pub fn same(result: isize, statement: impl FnOnce(&mut Musl) -> isize) {
    let mut m = Musl {
        at: 0,
        errno: unsafe { BEFORE },
    };
    assert!(statement(&mut m) == result);
    // No call is left, and `errno` is the same.
    unsafe {
        assert!(m.at == COUNT);
        assert!(m.errno == ERRNO);
    }
}

/// Checks one call independently of how the wrapper interprets its reply.
pub fn one_request(kind: &str, number: usize, registers: &[usize]) {
    unsafe {
        assert!(COUNT == 1);
        assert!(CALLS[0][0] == number);
        assert!(
            POINTS
                == if kind.as_bytes()[1] == b'o' || kind.len() == 12 {
                    1
                } else {
                    0
                }
        );
        let mut at = 0;
        while at < registers.len() {
            assert!(CALLS[0][at + 1] == registers[at]);
            at += 1;
        }
    }
}

/// Checks the call and gives the result that C has to see.
pub fn one_call(kind: &str, number: usize, registers: &[usize], before: i32) -> usize {
    one_request(kind, number, registers);
    unsafe {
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
    ($harness:ident, $native:path, $errno:path $(, $point:path)?: $($rows:tt)*) => {
        calls! { $harness, $native => calls::kernel, $errno $(, $point)?: $($rows)* }
    };
    ($harness:ident, $native:path => $model:path, $errno:path $(, $point:path)? $(; $attr:meta)*:
     $($(#[$row_attr:meta])* $kind:ident $name:ident($($arg:ident),*) => $number:ident [$($register:expr),*];)*) => {
        #[kani::proof]
        #[kani::unwind(8)]
        #[kani::stub($native, $model)]
        #[kani::stub($errno, calls::errno)]
        $(#[kani::stub($point, point)])?
        $(#[$attr])*
        #[allow(unused_unsafe, unused_assignments)]
        fn $harness() {
            #[allow(unused_imports)]
            use calls::Argument;
            let (chosen, before): (usize, i32) = (kani::any(), kani::any());
            unsafe { calls::ERRNO = before };
            let mut row = 0;
            $(
                $(#[$row_attr])*
                {
                    if chosen == row {
                        $(let $arg = Argument::free();)*
                        let result = unsafe { $name($($arg),*) };
                        let registers = [$(Argument::register($register)),*];
                        let want = calls::one_call(stringify!($kind), numbers::$number, &registers, before);
                        assert!(result == want as _);
                        return;
                    }
                    row += 1;
                }
            )*
        }
    };
}

/// Functions with several calls: the block runs one and gives its result to
/// `calls::same` with the statement of musl. The stubs are for all of them.
macro_rules! flows {
    ($stubs:tt $($harness:ident $body:block)*) => {$(flow!($stubs $harness $body);)*};
}
macro_rules! flow {
    ([$($from:path = $to:path),*] $harness:ident $body:block) => {
        #[kani::proof]
        #[kani::unwind(8)]
        $(#[kani::stub($from, $to)])*
        #[allow(unused_unsafe)]
        fn $harness() {
            #[allow(unused_imports)]
            use calls::Argument;
            calls::start();
            unsafe { $body }
        }
    };
}
