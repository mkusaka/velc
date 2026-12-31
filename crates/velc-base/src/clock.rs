//! The time of a clock of the kernel, from its vDSO if it has one.
use crate::{gate, vdso};
use vstd::prelude::*;

verus! {
#[derive(Default)]
#[repr(C)]
pub struct Timespec {
    pub sec: i64,
    pub nsec: i64,
}

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Keep the Verus-mode range formula explicit.
fn nanos_from_micros(us: i64) -> (r: Option<i64>)
    ensures
        if 0 <= us < 1_000_000 { exists |v:i64| r == Some(v) && v as int == us as int * 1000
            && 0 <= v < 1_000_000_000 }
        else { r == None },
{
    if 0 <= us && us < 1_000_000 { Some(us * 1000) } else { None }
}
}

const EIO: usize = 5;
const EINVAL: usize = 22;
const ENOSYS: i32 = 38;
const CLOCK_REALTIME: i32 = 0;

/// The kernel's raw result.
///
/// # Safety
/// `out` points to a writable native timespec.
#[inline(always)]
pub unsafe fn raw(clock: i32, out: *mut Timespec) -> usize {
    // Some vDSOs answer an error for a clock that the system call supports.
    match vdso::clock_gettime(clock, out) {
        Some(0) => return 0,
        Some(-22) => return EINVAL.wrapping_neg(),
        _ => {}
    }
    let to = out as usize;
    // SAFETY: the caller's contract.
    let r = unsafe { gate::raw(228, [clock as usize, to, 0, 0, 0, 0]) };
    if gate::error(r) != ENOSYS {
        return r;
    }
    if clock != CLOCK_REALTIME {
        return EINVAL.wrapping_neg();
    }
    // Native x86-64 timespec/timeval layout is two signed long fields.
    // SAFETY: as above.
    let r = unsafe { gate::raw(96, [to, 0, 0, 0, 0, 0]) };
    if gate::error(r) == 0 {
        // SAFETY: as above.
        let Some(ns) = nanos_from_micros(unsafe { (*out).nsec }) else {
            return EIO.wrapping_neg();
        };
        // SAFETY: as above.
        unsafe { (*out).nsec = ns };
    }
    r
}

/// Zero, or -1 with errno, as the C function answers. A call, for those who wait until a time.
///
/// # Safety
/// As `raw`.
#[inline(never)]
pub unsafe fn gettime(clock: i32, out: *mut Timespec) -> i32 {
    // SAFETY: the caller's contract.
    gate::publish(unsafe { raw(clock, out) }) as i32
}
