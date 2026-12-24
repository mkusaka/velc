//! Caller-selected stream only; never opens or searches any account database.
use core::ffi::{c_char, c_void};
use core::ptr;
use vstd::prelude::*;
#[repr(C)]
pub struct Spwd {
    name: *mut c_char,
    pass: *mut c_char,
    age: [i64; 6],
    flag: u64,
}
const _: () = assert!(size_of::<Spwd>() == 72);
static mut LINE: *mut c_char = ptr::null_mut();
static mut ENTRY: Spwd = Spwd {
    name: ptr::null_mut(),
    pass: ptr::null_mut(),
    age: [0; 6],
    flag: 0,
};
unsafe extern "C" {
    fn getline(line: *mut *mut c_char, cap: *mut usize, f: *mut c_void) -> isize;
    fn fprintf(f: *mut c_void, fmt: *const c_char, ...) -> i32;
    fn __velc_cancel_mode_metadata(mode: i32, old: *mut i32) -> i32;
}
verus! {
fn next_digit(n:i64,d:u8)->(r:Option<i64>)
 requires 0<=n, d<=9,
 ensures r.is_some() <==> n as int*10+d as int <= i64::MAX as int,
         r.is_some() ==> r.unwrap() as int == n as int*10+d as int,
{
 let d=d as i64;
 if n>(i64::MAX-d)/10 { None } else { Some(n*10+d) }
}
fn empty_precision(n:i64)->(r:i32)
 ensures r == if n == -1 {0i32} else {-1i32}
{ if n == -1 {0} else {-1} }
}
verus! {
spec fn decimal_suffix(s: Seq<u8>, i: int, n: int) -> Option<int>
    decreases s.len() - i
{
    if i < 0 || i >= s.len() { Some(n) }
    else if s[i] < 48 || s[i] > 57 { None }
    else {
        let value = 10*n+(s[i] as int-48);
        if value > i64::MAX as int { None } else { decimal_suffix(s,i+1,value) }
    }
}
#[allow(clippy::question_mark)] // The explicit early return is discharged by Verus.
fn field(s: &[u8]) -> (r: Option<i64>)
    ensures if s.is_empty() { r == Some(-1i64) }
        else { match r {
            Some(n) => n>=0 && decimal_suffix(s@,0,0)==Some(n as int),
            None => decimal_suffix(s@,0,0).is_none(),
        } }
{
    if s.is_empty() { return Some(-1); }
    let mut i=0;
    let mut n=0;
    while i<s.len()
        invariant i<=s.len(), n>=0, s.len()>0,
                  decimal_suffix(s@,0,0)==decimal_suffix(s@,i as int,n as int),
        decreases s.len()-i,
    {
        let b=s[i];
        if !(48..=57).contains(&b) { return None; }
        let Some(value)=next_digit(n,b-b'0') else { return None; };
        proof {
            assert(decimal_suffix(s@,i as int,n as int)
                == decimal_suffix(s@,i as int+1,value as int));
        }
        n=value;
        i+=1;
    }
    Some(n)
}
}
fn split(line: &[u8]) -> Option<(usize, usize, [i64; 7])> {
    let a = line.iter().position(|b| *b == b':')?;
    let tail = line.get(a + 1..)?;
    let b = a + 1 + tail.iter().position(|b| *b == b':')?;
    let mut tail = line.get(b + 1..)?;
    let mut nums = [0; 7];
    for (i, n) in nums.iter_mut().enumerate() {
        let delimiter = if i == 6 { b'\n' } else { b':' };
        let x = tail.iter().position(|b| *b == delimiter)?;
        *n = field(tail.get(..x)?)?;
        tail = tail.get(x + 1..)?;
    }
    Some((a, b, nums))
}
unsafe fn read_entry(f: *mut c_void) -> Option<*mut Spwd> {
    let mut cap = 0;
    let len = unsafe { getline(&raw mut LINE, &mut cap, f) };
    if len < 0 {
        return None;
    }
    let p = unsafe { LINE };
    let bytes = unsafe { core::slice::from_raw_parts(p.cast::<u8>(), len as usize) };
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let (a, b, n) = split(bytes.get(..end)?)?;
    let dst = &raw mut ENTRY;
    unsafe {
        p.add(a).write(0);
        p.add(b).write(0);
        dst.write(Spwd {
            name: p,
            pass: p.add(a + 1),
            age: [n[0], n[1], n[2], n[3], n[4], n[5]],
            flag: n[6] as u64,
        });
    }
    Some(dst)
}
/// Caller serializes calls and owns the FILE; the result is overwritten on reuse.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetspent(f: *mut c_void) -> *mut Spwd {
    let mut old = 0;
    if unsafe { __velc_cancel_mode_metadata(1, &mut old) } != 0 {
        return ptr::null_mut();
    }
    let r = unsafe { read_entry(f) }.unwrap_or(ptr::null_mut());
    unsafe { __velc_cancel_mode_metadata(old, ptr::null_mut()) };
    r
}
/// Only writes to the caller-selected FILE. All nonnull C strings must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putspent(s: *const Spwd, f: *mut c_void) -> i32 {
    let s = unsafe { &*s };
    let name = if s.name.is_null() {
        c"".as_ptr()
    } else {
        s.name.cast_const()
    };
    let pass = if s.pass.is_null() {
        c"".as_ptr()
    } else {
        s.pass.cast_const()
    };
    let [a, b, c, d, e, g] = s.age;
    let v = |n: i64| if n == -1 { 0i64 } else { n };
    let r = unsafe {
        fprintf(
            f,
            c"%s:%s:%.*ld:%.*ld:%.*ld:%.*ld:%.*ld:%.*ld:%.*lu\n".as_ptr(),
            name,
            pass,
            empty_precision(a),
            v(a),
            empty_precision(b),
            v(b),
            empty_precision(c),
            v(c),
            empty_precision(d),
            v(d),
            empty_precision(e),
            v(e),
            empty_precision(g),
            v(g),
            empty_precision(s.flag as i64),
            if s.flag == u64::MAX { 0u64 } else { s.flag },
        )
    };
    if r < 0 { -1 } else { 0 }
}
