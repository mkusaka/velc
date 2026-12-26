//! musl 1.2.6 deterministic RNG compatibility. Not cryptographic.
#![no_std]
use core::sync::atomic::{AtomicU64, Ordering};
use vstd::prelude::*;

static STATE: AtomicU64 = AtomicU64::new(0);

verus! {
spec fn reseeded(seed: u32) -> int { (seed as int - 1) % 0x100000000 }
spec fn next64(state: u64) -> int {
    (6364136223846793005int * state as int + 1) % 0x10000000000000000
}
spec fn next32(state: u32) -> int {
    (1103515245int * state as int + 12345) % 0x100000000
}
spec fn stage1(x:u32)->u32 {x ^ (x >> 11)}
spec fn stage2(x:u32)->u32 {x ^ ((x << 7) & 0x9d2c5680)}
spec fn stage3(x:u32)->u32 {x ^ ((x << 15) & 0xefc60000)}
spec fn tempered(x:u32)->u32 {
    let y=stage3(stage2(stage1(x)));
    y ^ (y >> 18)
}

#[inline(always)]
fn initial(seed:u32)->(r:u64) ensures r == reseeded(seed) {
    seed.wrapping_sub(1) as u64
}
#[inline(always)]
fn advance(s:u64)->(r:u64) ensures r == next64(s) {
    let x = s.wrapping_mul(6364136223846793005);
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(
            6364136223846793005int * s as int, 1, 0x10000000000000000);
    }
    x.wrapping_add(1)
}
#[inline(always)]
fn advance_r(s:u32)->(r:u32) ensures r == next32(s) {
    let x = s.wrapping_mul(1103515245);
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(
            1103515245int * s as int, 12345, 0x100000000);
    }
    x.wrapping_add(12345)
}
#[inline(always)]
fn output(s:u64)->(r:i32) ensures 0<=r<=i32::MAX, r == s as int / 0x200000000 {
    let n = s >> 33;
    assert(n<=0x7fffffffu64 && n==s/0x200000000u64)
        by(bit_vector) requires n==s>>33;
    n as i32
}
#[inline(always)]
fn output_r(s:u32)->(r:i32) ensures 0<=r<=i32::MAX, r==tempered(s) as int / 2 {
    let x = s ^ (s >> 11);
    let y = x ^ ((x << 7) & 0x9d2c5680);
    let z = y ^ ((y << 15) & 0xefc60000);
    let t = z ^ (z >> 18);
    assert(t==tempered(s));
    (t/2) as i32
}
}

// Linearization points: atomic store for srand and successful CAS for rand.
// CAS failure retries using the observed state; no locks or heap are involved.
#[unsafe(no_mangle)]
pub extern "C" fn srand(seed: u32) {
    STATE.store(initial(seed), Ordering::Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn rand() -> i32 {
    let mut state = STATE.load(Ordering::Relaxed);
    loop {
        let next = advance(state);
        match STATE.compare_exchange_weak(state, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return output(next),
            Err(observed) => state = observed,
        }
    }
}

/// # Safety
/// `seed` must refer to one aligned initialized writable unsigned,
/// exclusively accessed by the caller for this invocation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rand_r(seed: *mut u32) -> i32 {
    let next = advance_r(unsafe { seed.read() });
    unsafe { seed.write(next) };
    output_r(next)
}

// Separate state from rand/random. The pinned ABI's seed buffers and global
// parameters are not thread-safe: calls and accesses through the returned
// pointer must be externally serialized.
static mut STATE48: [u16; 7] = [0, 0, 0, 0xe66d, 0xdeec, 5, 11];
static mut PREVIOUS48: [u16; 3] = [0; 3];

verus! {
spec fn words48(lo: u16, mid: u16, hi: u16) -> int {
    lo as int + mid as int * 0x10000 + hi as int * 0x100000000
}

fn pack48(lo: u16, mid: u16, hi: u16) -> (r: u64)
    ensures r == words48(lo, mid, hi), r < 0x1000000000000
{
    lo as u64 + mid as u64 * 0x10000 + hi as u64 * 0x100000000
}

fn unpack48(x: u64) -> (r: [u16; 3])
    requires x < 0x1000000000000
    ensures words48(r[0], r[1], r[2]) == x
{
    let lo = x as u16;
    let mid = (x >> 16) as u16;
    let hi = (x >> 32) as u16;
    assert(lo as u64 | ((mid as u64) << 16) | ((hi as u64) << 32) == x)
        by(bit_vector) requires x < 0x1000000000000,
            lo == x as u16, mid == (x >> 16) as u16, hi == (x >> 32) as u16;
    assert(lo as u64 + (mid as u64) * 0x10000 + (hi as u64) * 0x100000000 ==
        lo as u64 | ((mid as u64) << 16) | ((hi as u64) << 32))
        by(bit_vector);
    [lo, mid, hi]
}

fn advance48(x: u64, a: u64, c: u16) -> (r: u64)
    requires x < 0x1000000000000, a < 0x1000000000000
    ensures r == (x as int * a as int + c as int) % 0x1000000000000,
        r < 0x1000000000000
{
    assert(x as int * a as int <= 0xffffffffffffint * 0xffffffffffffint)
        by(nonlinear_arith) requires 0 <= x <= 0xffffffffffff, 0 <= a <= 0xffffffffffff;
    (((x as u128) * (a as u128) + c as u128) % 0x1000000000000u128) as u64
}

fn positive48(x: u64) -> (r: i64)
    requires x < 0x1000000000000
    ensures r == x as int / 0x20000, 0 <= r <= i32::MAX
{
    (x / 0x20000) as i64
}

fn signed48(x: u64) -> (r: i64)
    requires x < 0x1000000000000
    ensures r == if x < 0x800000000000 { x as int / 0x10000 }
        else { x as int / 0x10000 - 0x100000000 }
{
    let upper = x / 0x10000;
    if upper < 0x80000000 { upper as i64 } else { upper as i64 - 0x100000000 }
}

fn seed_words48(low: u32) -> (r: [u16; 3])
    ensures words48(r[0], r[1], r[2]) == 0x330e + low as int * 0x10000
{
    unpack48(low as u64 * 0x10000 + 0x330e)
}

fn ieee48(x: u64) -> (r: u64)
    requires x < 0x1000000000000
    ensures r == 0x3ff0000000000000int + x as int * 16,
        0x3ff0000000000000 <= r < 0x4000000000000000
{
    0x3ff0000000000000 + x * 16
}
}

fn global48() -> *mut u16 {
    (&raw mut STATE48).cast()
}

/// # Safety
/// `p` points to three initialized, aligned, exclusively borrowed words.
/// Global parameters must not be concurrently modified.
unsafe fn step48(p: *mut u16) -> u64 {
    let g = global48();
    let (x, a, c) = unsafe {
        (
            pack48(p.read(), p.add(1).read(), p.add(2).read()),
            pack48(g.add(3).read(), g.add(4).read(), g.add(5).read()),
            g.add(6).read(),
        )
    };
    let result = advance48(x, a, c);
    unsafe { p.cast::<[u16; 3]>().write(unpack48(result)) };
    result
}

fn project48(x: u64) -> f64 {
    let mut y = f64::from_bits(ieee48(x));
    // Exact subtraction by Sterbenz. Preserve the sign of exact zero in
    // FE_DOWNWARD: ordinary Rust float ops may erase fenv sensitivity.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("subsd {y}, {unit}", y = inout(xmm_reg) y,
            unit = in(xmm_reg) 1.0f64, options(nomem, nostack, preserves_flags));
    }
    #[cfg(target_arch = "aarch64")]
    {
        y = arch::fp::sub64(y, 1.0);
    }
    y
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drand48() -> f64 {
    project48(unsafe { step48(global48()) })
}

/// # Safety
/// Caller supplies three initialized exclusive aligned words and serializes
/// against changes to the global rand48 parameters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn erand48(p: *mut u16) -> f64 {
    project48(unsafe { step48(p) })
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrand48() -> i64 {
    positive48(unsafe { step48(global48()) })
}

/// # Safety
/// Caller supplies three initialized exclusive aligned words and serializes
/// against changes to the global rand48 parameters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nrand48(p: *mut u16) -> i64 {
    positive48(unsafe { step48(p) })
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mrand48() -> i64 {
    signed48(unsafe { step48(global48()) })
}

/// # Safety
/// Caller supplies three initialized exclusive aligned words and serializes
/// against changes to the global rand48 parameters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jrand48(p: *mut u16) -> i64 {
    signed48(unsafe { step48(p) })
}

/// # Safety
/// Caller supplies three initialized aligned readable words and serializes
/// all accesses to global state and the previous-state buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seed48(p: *const u16) -> *mut u16 {
    let g = global48().cast::<[u16; 3]>();
    let old = &raw mut PREVIOUS48;
    unsafe {
        old.write(g.read());
        // Read after publishing the saved seed, including when p points
        // at the previous-state buffer returned by an earlier call.
        g.write(p.cast::<[u16; 3]>().read());
    }
    old.cast()
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn srand48(seed: i64) {
    let words = seed_words48(seed as u32);
    unsafe { seed48(words.as_ptr()) };
}

/// # Safety
/// Caller supplies seven readable aligned words and serializes global access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lcong48(p: *const u16) {
    unsafe { (&raw mut STATE48).write(p.cast::<[u16; 7]>().read()) };
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/rng.rs"]
mod bounded;
