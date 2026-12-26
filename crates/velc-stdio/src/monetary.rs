//! Monetary layout for the built-in locales (no currency symbol or grouping).
use super::{Input, Out, Spec, Target, VaList};
use core::ffi::{c_char, c_void};
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
fn mon_width(lp:usize,rp:usize,fw:usize,left:bool)->(r:Option<(i32,i32)>)
 ensures match r {
   Some((w,p))=>p as int==rp && w as int==if !left&&fw>lp+1+rp {fw as int}else{lp+1+rp},
   None=>lp+1+rp>i32::MAX as int || (!left&&fw>i32::MAX as int),
 },
{
    if lp>i32::MAX as usize||rp>i32::MAX as usize{return None;}
    let total=lp+1+rp;
    let w=if !left&&fw>total {fw}else{total};
    if w>i32::MAX as usize{return None;}
    Some((w as i32,rp as i32))
}
fn mon_advance(used:usize, cap:usize, result:i32)->(r:Option<usize>)
 requires used<=cap,cap<=isize::MAX,
 ensures match r {Some(k)=>result>=0&&result<cap-used&&k==used+result, None=>result<0||result>=cap-used},
{
    if result<0||result as usize>=cap-used {None}else{Some(used+result as usize)}
}
}
fn number(out: &mut Out<'_>, width: usize, precision: usize, bits: u64) -> Result<(), i32> {
    let fp = Spec {
        flags: 0,
        width,
        prec: Some(precision),
        len: 0,
        conv: b'f',
    };
    fp.floating(out, bits, true)
}
fn dim(f: &mut Input<'_>) -> Result<usize, i32> {
    if f.peek().is_ascii_digit() {
        f.number().ok_or(75)
    } else {
        Ok(0)
    }
}
fn render(p: *mut c_char, n: usize, fmt: *const c_char, mut ap: VaList) -> Result<usize, i32> {
    // Callers may pass a size that no object has.
    let n = n.min(isize::MAX as usize);
    // SAFETY: the C caller gives a format that ends and stays during the call.
    let mut f = unsafe { Input::new(fmt.cast()) };
    let mut used = 0;
    while used < n {
        let byte = f.pop();
        if byte == 0 {
            break;
        }
        if byte != b'%' || f.peek() == b'%' {
            if byte == b'%' {
                f.pop();
            }
            unsafe {
                p.add(used).write(byte as c_char);
            }
            used += 1;
            continue;
        }
        let mut left = false;
        loop {
            match f.peek() {
                b'=' => {
                    f.pop();
                    if f.pop() == 0 {
                        return Err(22);
                    }
                }
                b'-' => {
                    f.pop();
                    left = true;
                }
                b'^' | b'(' | b'+' | b'!' => {
                    f.pop();
                }
                _ => break,
            }
        }
        let fw = dim(&mut f)?;
        let lp = if f.peek() == b'#' {
            f.pop();
            dim(&mut f)?
        } else {
            0
        };
        let rp = if f.peek() == b'.' {
            f.pop();
            dim(&mut f)?
        } else {
            2
        };
        if !matches!(f.pop(), b'i' | b'n') {
            return Err(22);
        }
        let (w, r) = mon_width(lp, rp, fw, left).ok_or(75)?;
        let bits = ap.double_bits()?;
        let mut out = Out {
            target: Target::Buffer(unsafe { p.add(used) }.cast(), n - used),
            len: 0,
        };
        let result = number(&mut out, w as usize, r as usize, bits);
        out.terminate();
        let got = result
            .ok()
            .and_then(|_| i32::try_from(out.len).ok())
            .unwrap_or(-1);
        used = mon_advance(used, n, got).ok_or(7)?;
    }
    Ok(used)
}
fn dispatch(p: *mut c_char, n: usize, f: *const c_char, ap: *const VaList) -> isize {
    match render(p, n, f, unsafe { ap.read() }) {
        Ok(k) => k as isize,
        Err(e) => {
            unsafe {
                __errno_location().write(e);
            }
            -1
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn __velc_vmon(p: *mut c_char, n: usize, f: *const c_char, ap: *const VaList) -> isize {
    dispatch(p, n, f, ap)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_vmon_l(
    p: *mut c_char,
    n: usize,
    _l: *mut c_void,
    f: *const c_char,
    ap: *const VaList,
) -> isize {
    dispatch(p, n, f, ap)
}
