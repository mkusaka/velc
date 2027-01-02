//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words4 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, velc_base::errno::__errno_location:
    call prlimit(p,r,n,o) => prlimit64 [p,r,n,o];
    call getrusage(w,u) => getrusage [w,u];
}

static mut LIMIT_CALLS: [[usize; 5]; 2] = [[0; 5]; 2];
static mut LIMIT_COUNT: usize = 0;
static mut LIMIT_ERRORS: [i32; 2] = [0; 2];
static mut LIMIT_OUTPUT: [[u64; 2]; 2] = [[0; 2]; 2];
static mut LIMIT_INPUT: [Option<[u64; 2]>; 2] = [None; 2];

unsafe fn limit_kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    _: usize,
    _: usize,
) -> usize {
    unsafe {
        let at = LIMIT_COUNT;
        kani::assert(at < 2, "resource limit has at most one fallback");
        LIMIT_COUNT += 1;
        LIMIT_CALLS[at] = [n, a, b, c, d];
        let error = LIMIT_ERRORS[at];
        if n == numbers::prlimit64 {
            if c != 0 {
                LIMIT_INPUT[at] = Some(core::ptr::with_exposed_provenance::<[u64; 2]>(c).read());
            }
            if d != 0 && error == 0 {
                core::ptr::with_exposed_provenance_mut::<[u64; 2]>(d).write(LIMIT_OUTPUT[at]);
            }
        }
        if n == numbers::getrlimit {
            // Even a write on failure stays in the caller's private scratch slot.
            core::ptr::with_exposed_provenance_mut::<[u64; 2]>(b).write(LIMIT_OUTPUT[at]);
        }
        if n == numbers::setrlimit {
            LIMIT_INPUT[at] = Some(core::ptr::with_exposed_provenance::<[u64; 2]>(b).read());
        }
        (error as usize).wrapping_neg()
    }
}

#[cfg(target_arch = "x86_64")]
fn limit_native(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { limit_kernel(n, a, b, c, d, 0, 0) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, limit_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, limit_native))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn resource_limits() {
    use calls::Argument;
    let (resource, before): (i32, i32) = kani::any();
    let get: bool = kani::any();
    let mut buffer: [u64; 4] = kani::any();
    let original = buffer;
    let output: [[u64; 2]; 2] = kani::any();
    let errors = [
        if kani::any() {
            38
        } else {
            i32::from(kani::any::<u16>() & 4095)
        },
        i32::from(kani::any::<u16>() & 4095),
    ];
    let fallback = errors[0] == 38;
    let result = unsafe {
        calls::ERRNO = before;
        LIMIT_ERRORS = errors;
        LIMIT_OUTPUT = output;
        let ptr = buffer.as_mut_ptr().add(1).cast::<Rlimit>();
        let p = ptr.addr();
        let r = if get {
            getrlimit(resource, ptr)
        } else {
            setrlimit(resource, ptr)
        };
        let [
            [n, pid, selector, input, output],
            [legacy_n, legacy_selector, legacy_ptr, c, d],
        ] = LIMIT_CALLS;
        let inputs = LIMIT_INPUT;
        kani::assert(
            n == numbers::prlimit64
                && pid == 0
                && selector == resource.register()
                && (input, output) == if get { (0, p) } else { (p, 0) },
            "resource limit native request",
        );
        assert!(LIMIT_COUNT == if fallback { 2 } else { 1 });
        let same_input = |pair: Option<[u64; 2]>| {
            pair.is_some_and(|[cur, max]| cur == original[1] && max == original[2])
        };
        if fallback && get {
            assert!(
                legacy_n == numbers::getrlimit
                    && legacy_selector == resource.register()
                    && legacy_ptr != p
                    && c == 0
                    && d == 0
            );
        }
        if fallback && !get {
            assert!(
                legacy_n == numbers::setrlimit
                    && legacy_selector == resource.register()
                    && legacy_ptr == p
                    && c == 0
                    && d == 0
            );
            assert!(same_input(inputs[1]));
        }
        if !get {
            assert!(same_input(inputs[0]));
        }
        r
    };
    let which = usize::from(fallback);
    let error = errors[which];
    let want = if get && error == 0 {
        output[which]
    } else {
        [original[1], original[2]]
    };
    let errno = if error != 0 {
        error
    } else if get && fallback {
        38
    } else {
        before
    };
    kani::assert(
        buffer[0] == original[0]
            && buffer[1] == want[0]
            && buffer[2] == want[1]
            && buffer[3] == original[3]
            && result == if error == 0 { 0 } else { -1 }
            && unsafe { calls::ERRNO } == errno,
        "resource limit result, frame and errno",
    );
}
