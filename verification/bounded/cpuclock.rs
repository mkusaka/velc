//! Native clock entries against musl 1.2.6 src/time/.
use super::*;
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

static mut REQUEST: Option<(usize, i32)> = None;
static mut REPLY: (usize, i64, i64) = (0, 0, 0);

fn answer(n: usize, id: i32, out: &mut Time) -> usize {
    unsafe {
        let previous = REQUEST;
        kani::assert(previous.is_none(), "CPU clock makes one native call");
        REQUEST = Some((n, id));
        let (status, s, n) = REPLY;
        if status == 0 {
            *out = Time { s, n };
        }
        status
    }
}

#[cfg(target_arch = "aarch64")]
unsafe fn native_clock(
    n: usize,
    id: usize,
    out: usize,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
) -> usize {
    assert!(id == id as i32 as usize);
    unsafe {
        answer(
            n,
            id as i32,
            &mut *core::ptr::with_exposed_provenance_mut::<Time>(out),
        )
    }
}

#[kani::proof]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, native_clock)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::syscall, answer))]
#[kani::stub(super::__errno_location, calls::errno)]
fn cpu_queries() {
    // These Linux clock requests return zero or a Linux error, not a count.
    let error = (kani::any::<u16>() & 4095) as i32;
    let seconds = (kani::any::<u64>() >> 1) as i64;
    let nanos = i64::from(kani::any::<u32>() % 1_000_000_000);
    let before = kani::any();
    unsafe {
        REPLY = ((error as usize).wrapping_neg(), seconds, nanos);
        calls::ERRNO = before;
    }
    if kani::any() {
        let pid: i32 = kani::any();
        let id = (((!pid as u32) << 3) | 2) as i32;
        let mut words: [i32; 3] = kani::any();
        let old = words;
        let out = if error != 0 && kani::any() {
            core::ptr::without_provenance_mut(kani::any())
        } else {
            &mut words[1]
        };
        let result = unsafe { clock_getcpuclockid(pid, out) };
        let call = unsafe { REQUEST };
        kani::assert(
            call == Some((numbers::clock_getres, id)),
            "CPU clock ID queries native clock_getres",
        );
        let expected_error = if error == 22 { 3 } else { error };
        let expected_output = if error == 0 { id } else { old[1] };
        kani::assert(
            result == expected_error && words == [old[0], expected_output, old[2]],
            "CPU clock ID return and frame",
        );
        assert!(unsafe { calls::ERRNO } == before);
    } else {
        let result = clock();
        let call = unsafe { REQUEST };
        kani::assert(
            call == Some((numbers::clock_gettime, 2)),
            "clock selects the process CPU time clock",
        );
        let want = if error == 0 {
            i64::try_from(seconds as i128 * 1_000_000 + nanos as i128 / 1000).unwrap_or(-1)
        } else {
            -1
        };
        assert!(result == want);
        assert!(unsafe { calls::ERRNO } == if error == 0 { before } else { error });
    }
}

static mut ELAPSED: Option<i64> = None;
static mut REAL: u64 = 0;
static mut BEFORE: i32 = 0;

fn signed_convert(seconds: i64) -> f64 {
    unsafe {
        let prior = ELAPSED;
        assert!(prior.is_none() && calls::ERRNO == BEFORE);
        ELAPSED = Some(seconds);
        f64::from_bits(REAL)
    }
}

// musl difftime converts the signed difference, with subtraction defined in i64.
#[kani::proof]
#[kani::stub(super::convert_elapsed, signed_convert)]
#[kani::stub(super::__errno_location, calls::errno)]
fn elapsed_seconds() {
    let (t, base, bits, before): (i64, i64, u64, i32) = kani::any();
    let diff = i128::from(t) - i128::from(base);
    kani::assume(i128::from(i64::MIN) <= diff && diff <= i128::from(i64::MAX));
    unsafe {
        BEFORE = before;
        calls::ERRNO = before;
        REAL = bits;
    }
    let result = difftime(t, base);
    let observed = unsafe { ELAPSED };
    kani::assert(
        observed == Some(diff as i64),
        "difftime sends the signed difference to the native conversion",
    );
    assert!(result.to_bits() == bits && unsafe { calls::ERRNO } == before);
}
