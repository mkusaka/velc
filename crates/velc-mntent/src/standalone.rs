#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};
use vstd::prelude::*;
#[repr(C)]
pub struct Mnt {
    fs: *mut c_char,
    dir: *mut c_char,
    kind: *mut c_char,
    opts: *mut c_char,
    freq: i32,
    pass: i32,
}
const _: () = assert!(
    size_of::<Mnt>() == 40 && align_of::<Mnt>() == 8 && core::mem::offset_of!(Mnt, freq) == 32
);
unsafe extern "C" {
    fn strchr(p: *const c_char, c: i32) -> *mut c_char;
    fn fopen(p: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fclose(f: *mut c_void) -> i32;
    fn fgets(p: *mut c_char, n: i32, f: *mut c_void) -> *mut c_char;
    fn ferror(f: *mut c_void) -> i32;
    fn feof(f: *mut c_void) -> i32;
    fn getline(p: *mut *mut c_char, n: *mut usize, f: *mut c_void) -> isize;
    fn fscanf(f: *mut c_void, fmt: *const c_char, ...) -> i32;
    fn sscanf(p: *const c_char, fmt: *const c_char, ...) -> i32;
    fn fprintf(f: *mut c_void, fmt: *const c_char, ...) -> i32;
    fn fseek(f: *mut c_void, pos: i64, w: i32) -> i32;
    fn __errno_location() -> *mut i32;
}
verus! {
#[allow(clippy::manual_range_contains)]
fn space(c:u8)->(r:bool)
 ensures r==(c==32 || 9<=c<=13)
{c==32 || (9<=c && c<=13)}
fn stop(c:u8)->(r:bool)
 ensures r==(c==32 || c==9 || c==10)
{c==32||c==9||c==10}
fn token(b:&[u8],i:usize)->(r:(usize,usize))
 requires i<=b.len()
 ensures i<=r.0<=r.1<=b.len()
{
 let mut start=i;
 while start<b.len()
 invariant i<=start<=b.len()
 decreases b.len()-start
 {
  let Some(c)=b.get(start).copied()else{break;};
  if !space(c){break;}
  start+=1;
 }
 let mut end=start;
 while end<b.len()
 invariant start<=end<=b.len()
 decreases b.len()-end
 {
  let Some(c)=b.get(end).copied()else{break;};
  if stop(c){break;}
  end+=1;
 }
 (start,end)
}
fn fields(b:&[u8])->(r:[usize;8])
 ensures 0<=r[0]<=r[1]<=r[2]<=r[3]<=r[4]<=r[5]<=r[6]<=r[7]<=b.len()
{
 let (a,b1)=token(b,0);let (c,d)=token(b,b1);let (e,f)=token(b,d);let (g,h)=token(b,f);
 [a,b1,c,d,e,f,g,h]
}
#[allow(clippy::manual_range_contains)]
fn octal(c:u8)->(v:Option<u16>)
 ensures v==if 48<=c<=55{Some(((c as int)-48) as u16)}else{None}
{if 48<=c && c<=55{Some((c as u16)-48)}else{None}}
fn oct_step(v:u16,n:u16)->(r:u16)
 requires v<=255,n<=7
 ensures r==(v*8+n)%256,r<=255
{(v*8+n)%256}
spec fn od(c:u8)->bool {48<=c<=55}
spec fn decoded(v:[u8;4],n:usize)->(int,usize){
 if v[0]!=92 || n==1{(v[0] as int,1usize)}
 else if v[1]==92{(92int,2usize)}
 else if !od(v[1]){(92int,1usize)}
 else {
   let a=v[1] as int-48;
   let b=(a*8+v[2] as int-48)%256;
   let c=(b*8+v[3] as int-48)%256;
   let p=if n>=3 && od(v[2]) {if n==4 && od(v[3]){(c,4usize)}else{(b,3usize)}}else{(a,2usize)};
   if p.0==0{(92int,1usize)}else{p}
 }
}
#[allow(clippy::collapsible_if)]
fn escaped(v:[u8;4],n:usize)->(r:(u8,usize))
 requires 1<=n<=4
 ensures 1<=r.1<=n, (r.0 as int,r.1)==decoded(v,n),
 v[0]!=92 ==> r==(v[0],1usize),
 v[0]==92 && n>=2 && v[1]==92 ==> r==(92u8,2usize),
 r.1>1 && !(n>=2 && v[1]==92) ==> r.0!=0
{
 if v[0]!=92 || n==1{return(v[0],1);}
 if v[1]==92{return(92,2);}
 let Some(a)=octal(v[1])else{return(92,1);};
 let mut value=a;let mut width=2usize;
 if n>=3 {
  if let Some(b)=octal(v[2]){
   value=oct_step(value,b);width=3;
   if n==4{
    if let Some(c)=octal(v[3]){value=oct_step(value,c);width=4;}
   }
  }
 }
 if value==0{(92,1)}else{(value as u8,width)}
}
fn advance(i:usize,j:usize,t:usize,_n:usize)->(r:(usize,usize))
 requires j<=i<_n,1<=t<=_n-i
 ensures r.0 as int==i as int+t as int,r.1 as int==j as int+1,r.1<=r.0<=_n
{(i+t,j+1)}
fn option_delim(c:u8)->(r:bool)
 ensures r==(c==0 || c==44 || c==61)
{c==0 || c==44 || c==61}
fn prefix(s:&[u8],key:&[u8],i:usize)->(r:bool)
 requires i<=s.len()
 ensures r ==> i as int+key.len() as int<=s.len() as int &&
   (forall|j:int| 0<=j<key.len() ==> #[trigger] key[j]==s[i as int+j])
{
 if key.len()>s.len()-i{return false;}
 let mut j=0usize;
 while j<key.len()
 invariant j<=key.len(),i as int+key.len() as int<=s.len() as int,
 forall|k:int| 0<=k<j ==> #[trigger] key[k]==s[i as int+k]
 decreases key.len()-j
 {
  if key.get(j)!=s.get(i+j){return false;}
  j+=1;
 }
 true
}
fn locate(s:&[u8],key:&[u8])->(r:Option<usize>)
 ensures r.is_some() ==> r.unwrap() as int+key.len() as int<=s.len() as int &&
 (forall|j:int| 0<=j<key.len() ==> #[trigger] key[j]==s[r.unwrap() as int+j]) &&
 (r.unwrap()==0 || s[r.unwrap() as int-1]==44)
{
 let mut i=0usize;
 let mut candidate=true;
 loop
 invariant i<=s.len(),candidate ==> i==0 || s[i as int-1]==44
 decreases s.len()-i
 {
  if candidate && prefix(s,key,i){
   let c=s.get(i+key.len()).copied().unwrap_or(0);
   if option_delim(c){return Some(i);}
  }
  if i==s.len(){return None;}
  candidate=s.get(i).copied()==Some(44);
  i+=1;
 }
}
}
static mut INTERNAL: *mut c_char = ptr::null_mut();
static mut CAP: usize = 0;
static mut ONE: Mnt = Mnt {
    fs: ptr::null_mut(),
    dir: ptr::null_mut(),
    kind: ptr::null_mut(),
    opts: ptr::null_mut(),
    freq: 0,
    pass: 0,
};
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// A reader may hold ACTIVE for as long as its stream blocks, so fork does not
/// wait for it. The child has no other reader and starts with it free.
#[unsafe(no_mangle)]
extern "C" fn __velc_mntent_fork_gate(phase: i32) {
    if phase > 0 {
        ACTIVE.store(false, Ordering::Release);
    }
}
core::arch::global_asm!(".hidden __velc_mntent_fork_gate");
#[inline]
fn err(e: i32) {
    unsafe {
        __errno_location().write(e);
    }
}
unsafe fn unescape(p: *mut c_char, len: usize) -> *mut c_char {
    let p = p.cast::<u8>();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < len {
        let n = (len - i).min(4);
        let mut src = [0u8; 4];
        unsafe {
            ptr::copy_nonoverlapping(p.add(i), src.as_mut_ptr(), n);
        }
        let (value, take) = escaped(src, n);
        unsafe {
            p.add(j).write(value);
        }
        (i, j) = advance(i, j, take, len);
    }
    unsafe {
        p.add(j).write(0);
    }
    p.cast()
}
fn parse(f: *mut c_void, m: *mut Mnt, mut line: *mut c_char, n: i32, internal: bool) -> *mut Mnt {
    unsafe {
        (&raw mut (*m).freq).write(0);
        (&raw mut (*m).pass).write(0);
    }
    if !internal && n <= 0 {
        err(34);
        return ptr::null_mut();
    }
    loop {
        let read_ok = if internal {
            let ok = unsafe { getline(&raw mut INTERNAL, &raw mut CAP, f) } >= 0;
            line = unsafe { INTERNAL };
            ok
        } else {
            !unsafe { fgets(line, n, f) }.is_null()
        };
        if !read_ok || unsafe { feof(f) != 0 || ferror(f) != 0 } {
            return ptr::null_mut();
        }
        let bytes = unsafe { CStr::from_ptr(line) }.to_bytes();
        if unsafe { strchr(line, 10) }.is_null() {
            unsafe {
                fscanf(f, c"%*[^\n]%*[\n]".as_ptr());
            }
            err(34);
            return ptr::null_mut();
        }
        if bytes.len() > i32::MAX as usize {
            continue;
        }
        let [a, b, c, d, e, f1, g, h] = fields(bytes);
        let comment = bytes.get(a).copied() == Some(b'#');
        let empty = b == bytes.len();
        unsafe {
            sscanf(
                line.add(h),
                c" %d %d".as_ptr(),
                &raw mut (*m).freq,
                &raw mut (*m).pass,
            );
        }
        if comment || empty {
            continue;
        }
        unsafe {
            line.add(b).write(0);
            line.add(d).write(0);
            line.add(f1).write(0);
            line.add(h).write(0);
            (&raw mut (*m).fs).write(unescape(line.add(a), b - a));
            (&raw mut (*m).dir).write(unescape(line.add(c), d - c));
            (&raw mut (*m).kind).write(unescape(line.add(e), f1 - e));
            (&raw mut (*m).opts).write(unescape(line.add(g), h - g));
        }
        return m;
    }
}
/// # Safety
/// The filename and mode are readable NUL-terminated C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setmntent(p: *const c_char, mode: *const c_char) -> *mut c_void {
    unsafe { fopen(p, mode) }
}
/// # Safety
/// A non-null FILE belongs to the caller and remains closable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn endmntent(f: *mut c_void) -> i32 {
    if !f.is_null() {
        unsafe {
            fclose(f);
        }
    }
    1
}
/// # Safety
/// FILE is live; ent is writable, and buf has n writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getmntent_r(
    f: *mut c_void,
    m: *mut Mnt,
    buf: *mut c_char,
    n: i32,
) -> *mut Mnt {
    parse(f, m, buf, n, false)
}
/// # Safety
/// FILE is live. Results use process-global scratch storage and cannot
/// be used across calls; callers serialize ownership of returned records.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getmntent(f: *mut c_void) -> *mut Mnt {
    while ACTIVE
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
    let m = parse(f, &raw mut ONE, ptr::null_mut(), 0, true);
    ACTIVE.store(false, Ordering::Release);
    m
}
/// # Safety
/// FILE and all four NUL-terminated entry strings are valid and live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn addmntent(f: *mut c_void, m: *const Mnt) -> i32 {
    if unsafe { fseek(f, 0, 2) } != 0 {
        return 1;
    }
    let m = unsafe { &*m };
    i32::from(
        unsafe {
            fprintf(
                f,
                c"%s\t%s\t%s\t%s\t%d\t%d\n".as_ptr(),
                m.fs,
                m.dir,
                m.kind,
                m.opts,
                m.freq,
                m.pass,
            )
        } < 0,
    )
}
/// # Safety
/// Entry options and key are valid NUL-terminated C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hasmntopt(m: *const Mnt, key: *const c_char) -> *mut c_char {
    let p = unsafe { (*m).opts };
    let b = unsafe { CStr::from_ptr(p) }.to_bytes();
    let k = unsafe { CStr::from_ptr(key) }.to_bytes();
    match locate(b, k) {
        Some(i) => unsafe { p.add(i) },
        None => ptr::null_mut(),
    }
}
