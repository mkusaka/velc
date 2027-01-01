#![no_std]
mod scaled;
#[cfg(velc_ring_normalize)]
mod limbs;

#[cfg(velc_ring_normalize)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_ring_scale(
    x: *mut [u32; limbs::LIMBS],
    count: usize,
    digits: u32,
    point: i32,
    out: *mut [i32; 3],
) {
    let mut ring = limbs::Ring::new(unsafe { &mut *x }, count, digits);
    let s = ring.scale(point, &[18, 446744073, 709551615]);
    unsafe { out.write([s.first as i32, s.end as i32, s.exponent]); }
}

unsafe extern "C" {
    fn feraiseexcept(flags: i32) -> i32;
}

// The measured ordinary path: at most one decimal word, then the existing
// scaled normal conversion. Fall back without publishing effects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_ring_fast(p: *const u8, len: usize, fmt: i32, out: *mut u64) -> usize {
    let s = unsafe { core::slice::from_raw_parts(p, len) };
    let at = |i| s.get(i).copied().unwrap_or(0);
    let mut i = 0usize;
    while matches!(at(i), 9..=13 | 32) {
        i += 1;
    }
    let neg = at(i) == b'-';
    if matches!(at(i), b'-' | b'+') {
        i += 1;
    }
    let mut word = 0u64;
    let mut count = 0u32;
    let mut scale = 0i64;
    let mut point = false;
    loop {
        let c = at(i);
        if c == b'.' && !point {
            point = true;
            i += 1;
        } else if c.is_ascii_digit() {
            if count == 19 {
                return 0;
            }
            word = 10 * word + u64::from(c - b'0');
            count += 1;
            scale -= i64::from(point);
            i += 1;
        } else {
            break;
        }
    }
    if count == 0 || matches!(at(i), b'x' | b'X') {
        return 0;
    }
    if matches!(at(i), b'e' | b'E') {
        i += 1;
        let neg_exp = at(i) == b'-';
        if matches!(at(i), b'+' | b'-') {
            i += 1;
        }
        if !at(i).is_ascii_digit() {
            return 0;
        }
        let mut exp = 0;
        while let c @ b'0'..=b'9' = at(i) {
            exp = 10 * exp + i64::from(c - b'0');
            if exp > 370 {
                return 0;
            }
            i += 1;
        }
        scale += if neg_exp { -exp } else { exp };
    }
    let used = i;
    if fmt & 2 != 0 && used != len {
        return 0;
    }
    let double = fmt & 1 != 0;
    let sign = u64::from(neg) << if double { 63 } else { 31 };
    let (bits, inexact) = if word == 0 {
        (0, false)
    } else if scale == 0 && word <= 16777216 {
        (if double { (word as f64).to_bits() } else { u64::from((word as f32).to_bits()) }, false)
    } else {
        let mut ctl = 0u16;
        unsafe { core::arch::asm!("fnstcw word ptr [{p}]",p=in(reg)&mut ctl,options(nostack)); }
        let to = if double { scaled::Format { bits:53, emin:-1074 } }
            else { scaled::Format { bits:24, emin:-149 } };
        let Some(r) = scaled::normal((u128::from(word),0,false),scale,neg,to,u32::from(ctl>>10)&3)
            else { return 0; };
        r
    };
    if inexact { unsafe { feraiseexcept(0x20); } }
    unsafe { out.write(bits | sign); }
    used
}
