//! The exported functions on pthread attributes against the statements of
//! musl 1.2.6, for all contents of an object and all arguments. The kernel's
//! answer to the two probes is free.
use super::complex::{cimag, cimagf, conj, conjf, cproj, cprojf, creal, crealf};
use super::pthread::*;
use core::sync::atomic::Ordering;
use velc_math::complex::{C32, C64};
use velc_thread::attributes::{PI, PI_SLOT, ROBUST, ROBUST_SLOTS, ThreadAttr};
use vstd::prelude::Tracked;

type Raw = [u32; 14];
fn attr(words: &mut Raw) -> *mut ThreadAttr {
    words.as_mut_ptr().cast()
}
#[repr(align(8))]
struct Object(Raw);
fn low(n: usize) -> u32 {
    n as u32
}
fn high(n: usize) -> u32 {
    (n >> 32) as u32
}

/// The words of an object after a call that returned `r`.
fn after(r: i32, want: i32, new: &Raw, old: &Raw, changed: &[(usize, u32)]) {
    let mut expected = *old;
    if want == 0 {
        for &(at, word) in changed {
            expected[at] = word;
        }
    }
    let at: usize = kani::any();
    kani::assume(at < expected.len());
    assert!(r == want && new[at] == expected[at]);
}

static mut PROBE: Option<(usize, [usize; 6], i32)> = None;
fn kernel(number: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let error: usize = kani::any();
    kani::assume(error < 4096);
    unsafe {
        let previous = PROBE;
        kani::assert(previous.is_none(), "mutex probe issued twice");
        if a != 0 && a == PI_SLOT.load(Ordering::Relaxed) {
            let lock = core::ptr::with_exposed_provenance::<u32>(a);
            kani::assert(
                lock.read() == 0,
                "mutex probe starts with an unlocked futex",
            );
        }
        PROBE = Some((number, [a, b, c, d, e, f], error as i32));
    }
    0usize.wrapping_sub(error)
}
#[cfg(target_arch = "x86_64")]
fn kernel_x86(number: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    kernel(number, a, b, c, d, 0, 0)
}

fn check_probe(choice: u8, n: i32, pi: i32, robust: i32) -> i32 {
    let known = if choice == 5 { robust } else { pi };
    let applies = n == 1 && matches!(choice, 5 | 6);
    let missed = applies && known < 0;
    let reply = unsafe { PROBE };
    kani::assert(reply.is_some() == missed, "mutex probe call count");
    let mut result = if applies { known } else { 0 };
    if let Some((number, words, error)) = reply {
        // musl pthread_mutexattr_setrobust.c and pthread_mutexattr_setprotocol.c.
        // The local addresses identify the objects, not the order supplied to raw.
        let (call, args) = if choice == 5 {
            let [head, len] = [0, 1].map(|i: usize| ROBUST_SLOTS[i].load(Ordering::Relaxed));
            (numbers::get_robust_list, [0, head, len, 0, 0, 0])
        } else {
            (
                numbers::futex,
                [PI_SLOT.load(Ordering::Relaxed), 6, 0, 0, 0, 0],
            )
        };
        let [a, b, c, d, e, f] = words;
        let [wa, wb, wc, wd, we, wf] = args;
        kani::assert(
            number == call && a == wa && b == wb && c == wc && d == wd && e == we && f == wf,
            "mutex probe native number and operands",
        );
        result = error;
    }
    kani::assert(
        PI.load(Ordering::Relaxed) == if missed && choice == 6 { result } else { pi },
        "mutex PI cache frame",
    );
    kani::assert(
        ROBUST.load(Ordering::Relaxed)
            == if missed && choice == 5 {
                result
            } else {
                robust
            },
        "mutex robust cache frame",
    );
    result
}

#[kani::proof]
#[kani::unwind(16)]
fn thread_setters() {
    let mut o = Object(kani::any());
    let old = o.0;
    let (n, size, at): (i32, usize, usize) = (kani::any(), kani::any(), kani::any());
    let flag = if n as u32 > 1 { 22 } else { 0 };
    let stack = if size.wrapping_sub(2048) > usize::MAX / 4 {
        22
    } else {
        0
    };
    let a = attr(&mut o.0);
    unsafe {
        match kani::any::<u8>() {
            0 => after(
                pthread_attr_setdetachstate(&mut *a, n),
                flag,
                &o.0,
                &old,
                &[(6, n as u32)],
            ),
            1 => after(
                pthread_attr_setinheritsched(&mut *a, n),
                flag,
                &o.0,
                &old,
                &[(7, n as u32)],
            ),
            2 => after(
                pthread_attr_setschedpolicy(&mut *a, n),
                0,
                &o.0,
                &old,
                &[(8, n as u32)],
            ),
            3 => after(
                pthread_attr_setschedparam(&mut *a, &n),
                0,
                &o.0,
                &old,
                &[(9, n as u32)],
            ),
            4 => {
                let want = match n {
                    0 => 0,
                    1 => 95,
                    _ => 22,
                };
                after(pthread_attr_setscope(a, n), want, &o.0, &old, &[]);
            }
            5 => {
                let want = if size > usize::MAX / 8 { 22 } else { 0 };
                after(
                    pthread_attr_setguardsize(&mut *a, size),
                    want,
                    &o.0,
                    &old,
                    &[(2, low(size)), (3, high(size))],
                );
            }
            6 => {
                let r = pthread_attr_setstacksize(&mut *a, size);
                after(
                    r,
                    stack,
                    &o.0,
                    &old,
                    &[(0, low(size)), (1, high(size)), (4, 0), (5, 0)],
                );
            }
            _ => {
                let end = at.wrapping_add(size);
                let r = pthread_attr_setstack(&mut *a, core::ptr::without_provenance_mut(at), size);
                after(
                    r,
                    stack,
                    &o.0,
                    &old,
                    &[
                        (0, low(size)),
                        (1, high(size)),
                        (4, low(end)),
                        (5, high(end)),
                    ],
                );
            }
        }
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn thread_getters() {
    let mut o = Object(kani::any());
    let old = o.0;
    let word = |at: usize| old[at] as usize | (old[at + 1] as usize) << 32;
    let (old_n, old_size, old_at): (i32, usize, usize) = (kani::any(), kani::any(), kani::any());
    let (mut n, mut size, mut at) = (old_n, old_size, core::ptr::without_provenance_mut(old_at));
    let a = attr(&mut o.0);
    unsafe {
        match kani::any::<u8>() {
            0 => assert!(
                pthread_attr_getdetachstate(&*a, &mut n, Tracked::assume_new()) == 0
                    && n as u32 == old[6]
            ),
            1 => assert!(
                pthread_attr_getinheritsched(&*a, &mut n, Tracked::assume_new()) == 0
                    && n as u32 == old[7]
            ),
            2 => assert!(
                pthread_attr_getschedpolicy(&*a, &mut n, Tracked::assume_new()) == 0
                    && n as u32 == old[8]
            ),
            3 => assert!(
                pthread_attr_getschedparam(&*a, &mut n, Tracked::assume_new()) == 0
                    && n as u32 == old[9]
            ),
            4 => assert!(pthread_attr_getscope(a, &mut n, Tracked::assume_new()) == 0 && n == 0),
            5 => assert!(
                pthread_attr_getguardsize(&*a, &mut size, Tracked::assume_new()) == 0
                    && size == word(2)
            ),
            6 => assert!(
                pthread_attr_getstacksize(&*a, &mut size, Tracked::assume_new()) == 0
                    && size == word(0)
            ),
            _ => {
                let r = pthread_attr_getstack(
                    &*a,
                    &mut at,
                    &mut size,
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                if word(4) == 0 {
                    kani::assert(
                        r == 22 && size == old_size && at.addr() == old_at,
                        "getstack error preserves both outputs",
                    );
                } else {
                    assert!(
                        r == 0 && size == word(0) && at.addr() == word(4).wrapping_sub(word(0))
                    );
                }
            }
        }
    }
    let at: usize = kani::any();
    kani::assume(at < old.len());
    assert!(o.0[at] == old[at]);
}

#[kani::proof]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::native_syscall, kernel)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(velc_thread::attributes::raw, kernel_x86)
)]
fn word_attributes() {
    let (old, n): (u32, i32) = (kani::any(), kani::any());
    let mut a = old;
    let flag = if n as u32 > 1 { 22 } else { 0 };
    // Another call may have asked the kernel before.
    let (pi, robust): (i32, i32) = (kani::any(), kani::any());
    kani::assume((-1..4096).contains(&pi) && (-1..4096).contains(&robust));
    PI.store(pi, Ordering::Relaxed);
    ROBUST.store(robust, Ordering::Relaxed);
    let choice: u8 = kani::any();
    let (r, want, new) = {
        match choice {
            0 => (
                pthread_mutexattr_settype(&mut a, n),
                if n as u32 > 2 { 22 } else { 0 },
                old & !3 | n as u32,
            ),
            1 => (
                pthread_mutexattr_setpshared(&mut a, n),
                flag,
                old & !128 | (n as u32) << 7,
            ),
            2 => (
                pthread_condattr_setpshared(&mut a, n),
                flag,
                old & 0x7fff_ffff | (n as u32) << 31,
            ),
            3 => (
                pthread_barrierattr_setpshared(&mut a, n),
                flag,
                (n as u32) << 31,
            ),
            4 => {
                let want = if n < 0 || (n as u32).wrapping_sub(2) < 2 {
                    22
                } else {
                    0
                };
                (
                    pthread_condattr_setclock(&mut a, n),
                    want,
                    old & 0x8000_0000 | n as u32,
                )
            }
            5 => {
                let r = pthread_mutexattr_setrobust(&mut a, n);
                (
                    r,
                    if n == 1 {
                        check_probe(choice, n, pi, robust)
                    } else {
                        flag
                    },
                    old & !4 | (n as u32) << 2,
                )
            }
            6 => {
                let r = pthread_mutexattr_setprotocol(&mut a, n);
                let want = match n {
                    0 => 0,
                    1 => check_probe(choice, n, pi, robust),
                    2 => 95,
                    _ => 22,
                };
                (r, want, old & !8 | (n as u32) << 3)
            }
            7 => (pthread_mutexattr_init(&mut a, Tracked::assume_new()), 0, 0),
            8 => (pthread_condattr_init(&mut a, Tracked::assume_new()), 0, 0),
            _ => (
                pthread_barrierattr_init(&mut a, Tracked::assume_new()),
                0,
                0,
            ),
        }
    };
    if n != 1 || !matches!(choice, 5 | 6) {
        check_probe(choice, n, pi, robust);
    }
    assert!(r == want && a == if want == 0 { new } else { old });
}

#[kani::proof]
fn word_getters() {
    let old: u32 = kani::any();
    let mut out: i32 = kani::any();
    let slot = Tracked::assume_new();
    let (r, want) = match kani::any::<u8>() {
        0 => (pthread_mutexattr_gettype(&old, &mut out, slot), old & 3),
        1 => (
            pthread_mutexattr_getrobust(&old, &mut out, slot),
            old / 4 % 2,
        ),
        2 => (
            pthread_mutexattr_getprotocol(&old, &mut out, slot),
            old / 8 % 2,
        ),
        3 => (
            pthread_mutexattr_getpshared(&old, &mut out, slot),
            old / 128 % 2,
        ),
        4 => (
            pthread_condattr_getclock(&old, &mut out, slot),
            old & 0x7fff_ffff,
        ),
        5 => (pthread_condattr_getpshared(&old, &mut out, slot), old >> 31),
        _ => (
            pthread_barrierattr_getpshared(&old, &mut out, slot),
            u32::from(old != 0),
        ),
    };
    assert!(r == 0 && out as u32 == want);
}

// The parts, the conjugate and the projection of a complex number, for all
// encodings. A projection of an infinity is +infinity with a signed zero.
macro_rules! parts {
    ($name:ident, $c:ident, $f:ty, $real:ident, $imag:ident, $conj:ident, $proj:ident) => {
        #[kani::proof]
        fn $name() {
            let (x, y): ($f, $f) = (kani::any(), kani::any());
            let z = $c { re: x, im: y };
            let bits = |z: $c| (z.re.to_bits(), z.im.to_bits());
            assert!($real(z).to_bits() == x.to_bits() && $imag(z).to_bits() == y.to_bits());
            assert!(bits($conj(z)) == (x.to_bits(), (-y).to_bits()));
            let zero: $f = 0.0;
            let want = if x.is_infinite() || y.is_infinite() {
                (<$f>::INFINITY, zero.copysign(y))
            } else {
                (x, y)
            };
            assert!(bits($proj(z)) == (want.0.to_bits(), want.1.to_bits()));
        }
    };
}
parts!(float_parts, C32, f32, crealf, cimagf, conjf, cprojf);
parts!(double_parts, C64, f64, creal, cimag, conj, cproj);

use super::signal::{
    kill, sigaddset, sigandset, sigdelset, sigemptyset, sigfillset, sigisemptyset, sigismember,
    sigorset, sigpending,
};

#[kani::proof]
#[kani::unwind(51)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn signal_sets() {
    use core::mem::MaybeUninit;
    use velc_thread::mask::SigSet;

    // Both musl ABIs have 16 unsigned longs per sigset_t and _NSIG == 65.
    // Three starts in one arena cover exact aliases and every relevant overlap.
    let old: [u64; 50] = kani::any();
    let (d, l, r, at): (usize, usize, usize, usize) = kani::any();
    kani::assume((1..=33).contains(&d) && (1..=33).contains(&l) && (1..=33).contains(&r));
    kani::assume(at < old.len());
    let (sig, before): (i32, i32) = kani::any();
    let op = kani::any::<u8>() & 7;
    let index = (sig as u32).wrapping_sub(1);
    let in_range = index < 64;
    let mutable = in_range && (sig as u32).wrapping_sub(32) >= 3;
    let bit = 1u64.rotate_left(index);
    let read_dest = (matches!(op, 2 | 3) && mutable) || (op == 4 && in_range) || op == 7;
    let binary = matches!(op, 5 | 6);
    let full: bool = kani::any();
    let mut arena = if full {
        MaybeUninit::new(old)
    } else {
        MaybeUninit::uninit()
    };
    let words = arena.as_mut_ptr().cast::<u64>();
    let (result, expected, errno) = match op {
        0 => (0, Some(0), before),
        1 => (0, Some(0xffff_fffc_7fff_ffff), before),
        2 if mutable => (0, Some(old[d] | bit), before),
        3 if mutable => (0, Some(old[d] & !bit), before),
        2 | 3 => (-1, None, 22),
        4 => (i32::from(in_range && old[d] & bit != 0), None, before),
        5 => (0, Some(old[l] | old[r]), before),
        6 => (0, Some(old[l] & old[r]), before),
        _ => (i32::from(old[d] == 0), None, before),
    };
    unsafe {
        if !full && read_dest {
            words.add(d).write(old[d]);
        }
        if !full && binary {
            words.add(l).write(old[l]);
            words.add(r).write(old[r]);
        }
        let set = if ((matches!(op, 2 | 3) && !mutable) || (op == 4 && !in_range)) && kani::any() {
            core::ptr::without_provenance_mut::<SigSet>(kani::any())
        } else {
            words.add(d).cast()
        };
        calls::ERRNO = before;
        let actual = match op {
            0 => sigemptyset(set),
            1 => sigfillset(set),
            2 => sigaddset(set, sig),
            3 => sigdelset(set, sig),
            4 => sigismember(set, sig),
            5 => sigorset(set, words.add(l).cast(), words.add(r).cast()),
            6 => sigandset(set, words.add(l).cast(), words.add(r).cast()),
            _ => sigisemptyset(set),
        };
        kani::assert(
            actual == result && calls::ERRNO == errno,
            "sigset result and errno",
        );
        if let Some(expected) = expected {
            kani::assert(words.add(d).read() == expected, "sigset low word");
        }
        if (at != d || expected.is_none())
            && (full || (read_dest && at == d) || (binary && (at == l || at == r)))
        {
            kani::assert(
                words.add(at).read() == old[at],
                "sigset preserves other words",
            );
        }
    }
}
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

static mut ERROR_RECORD: *mut u8 = core::ptr::null_mut();
#[cfg(target_arch = "x86_64")]
fn error_record() -> *mut u8 {
    unsafe { ERROR_RECORD }
}
#[cfg(target_arch = "aarch64")]
unsafe fn error_record() -> *mut u8 {
    unsafe { ERROR_RECORD }
}

// musl src/{errno/__errno_location,network/h_errno}.c selects the current
// record's fields, or the process object for the initial thread's h_errno.
#[kani::proof]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(velc_base::raw::current_tp, error_record)
)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::thread_record, error_record)
)]
fn error_slots() {
    use super::{errno::__errno_location, netdb::__h_errno_location};
    #[repr(C)]
    struct ErrorImage {
        prefix: [u64; 6],
        tid: i32,
        errno: i32,
        middle: [u64; 4],
        stack: u64,
        suffix: [u64; 8],
        h_errno: i32,
        neighbor: i32,
    }
    const _: () = assert!(size_of::<ErrorImage>() == 168);
    let (errno, host, neighbor, stack): (i32, i32, i32, u64) = kani::any();
    let later: Option<i32> = kani::any();
    let (prefix, tid, middle, suffix): ([u64; 6], i32, [u64; 4], [u64; 8]) = kani::any();
    let mut record = ErrorImage {
        prefix,
        tid,
        errno,
        middle,
        stack,
        suffix,
        h_errno: host,
        neighbor,
    };
    unsafe {
        ERROR_RECORD = (&raw mut record).cast();
        if let Some(value) = later {
            velc_base::raw::h_errno = value;
        }
        let e = __errno_location();
        let h = __h_errno_location();
        kani::assert(
            e == &raw mut record.errno,
            "errno_location returns the current record field",
        );
        let expected = if stack == 0 {
            &raw mut velc_base::raw::h_errno
        } else {
            &raw mut record.h_errno
        };
        kani::assert(
            h == expected,
            "h_errno_location selects the process or thread field",
        );
        assert!(e.read() == errno && record.neighbor == neighbor);
        let at = usize::from(kani::any::<u8>());
        assert!(
            record.prefix[at % 6] == prefix[at % 6]
                && record.middle[at % 4] == middle[at % 4]
                && record.suffix[at % 8] == suffix[at % 8]
                && record.tid == tid
                && record.stack == stack
                && record.h_errno == host
        );
        assert!(velc_base::raw::h_errno == later.unwrap_or(0));
        assert!(h.read() == if stack == 0 { later.unwrap_or(0) } else { host });
    }
}

#[cfg(target_arch = "aarch64")]
calls! { all, velc_base::arch::native_syscall, velc_base::errno::__errno_location:
    status kill(p,s) => kill [p,s];
    status sigpending(s) => rt_sigpending [s,8usize];
}

#[cfg(target_arch = "x86_64")]
calls! { all, velc_thread::mask::sys => calls::words4, velc_base::errno::__errno_location:
    status kill(p,s) => kill [p,s];
    status sigpending(s) => rt_sigpending [s,8usize];
}
