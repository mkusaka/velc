//! The exported functions on pthread attributes against the statements of
//! musl 1.2.6, for all contents of an object and all arguments. The kernel's
//! answer to the two probes is free.
use super::complex::{cimag, cimagf, conj, conjf, cproj, cprojf, creal, crealf};
use super::pthread::*;
use core::sync::atomic::Ordering;
use velc_math::complex::{C32, C64};
use velc_thread::attributes::{PI, ROBUST, ThreadAttr};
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

fn kernel(_: usize, _: usize, _: usize, _: usize, _: usize) -> usize {
    let error: usize = kani::any();
    kani::assume(error < 4096);
    unsafe { PROBE = Some(error as i32) };
    0usize.wrapping_sub(error)
}
static mut PROBE: Option<i32> = None;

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
    let (mut n, mut size, mut at) = (77i32, 77usize, core::ptr::without_provenance_mut(77));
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
                    assert!(r == 22 && size == 77 && at.addr() == 77);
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
#[kani::stub(velc_thread::attributes::raw, kernel)]
fn word_attributes() {
    let (old, n): (u32, i32) = (kani::any(), kani::any());
    let mut a = old;
    let flag = if n as u32 > 1 { 22 } else { 0 };
    // Another call may have asked the kernel before.
    let known: i32 = kani::any();
    kani::assume((-1..4096).contains(&known));
    PI.store(known, Ordering::Relaxed);
    ROBUST.store(known, Ordering::Relaxed);
    let probe = || {
        let answer = unsafe { PROBE };
        assert!(answer.is_none() || n == 1 && known < 0);
        if known >= 0 {
            known
        } else {
            answer.unwrap_or(0)
        }
    };
    let (r, want, new) = {
        match kani::any::<u8>() {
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
                    if n == 1 { probe() } else { flag },
                    old & !4 | (n as u32) << 2,
                )
            }
            6 => {
                let r = pthread_mutexattr_setprotocol(&mut a, n);
                let want = match n {
                    0 => 0,
                    1 => probe(),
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
    assert!(r == want && a == if want == 0 { new } else { old });
}

#[kani::proof]
fn word_getters() {
    let old: u32 = kani::any();
    let mut out = 77;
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

use super::signal::{kill, sigpending};
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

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
