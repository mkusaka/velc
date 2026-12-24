#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr, slice,
};
use vstd::prelude::*;
const BAD: *mut c_void = usize::MAX as *mut c_void;
const HEAD: usize = 20;
const PREFIX: usize = size_of::<usize>();
const PATH: usize = 4096;
#[cfg(target_arch = "x86_64")]
#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    nlink: u64,
    mode: u32,
    uid: u32,
    gid: u32,
    pad: u32,
    rdev: u64,
    len: i64,
    tail: [u64; 11],
}
#[cfg(target_arch = "aarch64")]
#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    mode: u32,
    nlink: u32,
    uid: u32,
    gid: u32,
    rdev: u64,
    pad: u64,
    len: i64,
    tail: [u64; 9],
}
#[cfg(target_arch = "x86_64")]
const _: () = assert!(size_of::<Stat>() == 144 && core::mem::offset_of!(Stat, len) == 48);
#[cfg(target_arch = "aarch64")]
const _: () = assert!(size_of::<Stat>() == 128 && core::mem::offset_of!(Stat, len) == 48);
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(p: *const c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn fstat(fd: i32, st: *mut Stat) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    fn mmap(a: *mut c_void, n: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> *mut c_void;
    fn mprotect(a: *mut c_void, n: usize, prot: i32) -> i32;
    fn munmap(a: *mut c_void, n: usize) -> i32;
    fn memchr(p: *const c_void, c: i32, n: usize) -> *mut c_void;
    fn getenv(n: *const c_char) -> *mut c_char;
    fn nl_langinfo(item: i32) -> *mut c_char;
    fn __getauxval(k: usize) -> usize;
    fn __errno_location() -> *mut i32;
}
verus! {
fn secure_policy(flag:usize,failed:bool)->(r:bool)
 ensures r==(flag!=0 || failed)
{flag!=0 || failed}
fn room(n:usize,at:usize,need:usize)->(b:bool)
 ensures b==(at as int+need as int<=n as int)
{at<=n && need<=n-at}
fn path_room(at:usize,len:usize)->(b:bool)
 ensures b==((at as int+len as int) < 4096)
{at<4096 && len<4096-at}
#[allow(clippy::manual_range_contains)]
fn header_size(n:usize,body:u32)->(b:bool)
 ensures b==(20int+body as int==n as int)
{n>=20 && n-20==body as usize}
fn word(b:&[u8],i:usize)->(r:Option<u32>)
 ensures r.is_some()==(i as int+4<=b.len() as int),
 r.is_some() ==> r.unwrap() as int==
   (b[i as int] as int*16777216)+(b[i as int+1] as int*65536)+(b[i as int+2] as int*256)+(b[i as int+3] as int)
{
 if !room(b.len(),i,4){return None;}
 let a=b.get(i).copied();
 let c=b.get(i+1).copied();
 let d=b.get(i+2).copied();
 let e=b.get(i+3).copied();
 match (a,c,d,e) {
  (Some(a),Some(c),Some(d),Some(e))=>Some(a as u32*16777216+c as u32*65536+d as u32*256+e as u32),
  _=>None
 }
}
fn records(n:usize,start:usize,count:usize)->(ok:bool)
 ensures ok==(start as int+count as int*12<=n as int)
{
 if start>n{return false;}
 let cap=(n-start)/12;
 proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod((n-start) as int,12);}
 count<=cap
}
fn bound(start:usize,_count:usize,i:usize,_n:usize)->(r:usize)
 requires i<_count,start as int+_count as int*12<=_n as int
 ensures r as int==start as int+i as int*12, r as int+12<=_n as int
{start+i*12}
#[allow(clippy::question_mark)]
fn find(b:&[u8],start:usize,count:usize,key:u32)->(res:Option<usize>)
 ensures res.is_some() ==> res.unwrap() as int+12<=b.len() as int && res.unwrap()>=start &&
  (res.unwrap()-start)%12==0 && (res.unwrap()-start)/12<count &&
  word_view(b@,res.unwrap() as int)==key as int
{
 if !records(b.len(),start,count){return None;}
 let mut lo=0usize;let mut hi=count;
 while lo<hi
 invariant 0<=lo<=hi<=count,start as int+count as int*12<=b.len() as int
 decreases hi-lo
 {
  let mid=lo+(hi-lo)/2;
  let at=bound(start,count,mid,b.len());
  if let Some(id)=word(b,at) {
   if id==key{
    proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse((at-start) as int,12,mid as int,0);}
    return Some(at);
   }
   if id<key{lo=mid+1;}else{hi=mid;}
  }else{return None;}
 }
 None
}
spec fn word_view(b:Seq<u8>,i:int)->int
{b[i] as int*16777216+b[i+1] as int*65536+b[i+2] as int*256+b[i+3] as int}
fn nul(b:&[u8],start:usize)->(r:Option<usize>)
 ensures r.is_some() ==> start<=r.unwrap()<b.len() && b[r.unwrap() as int]==0 &&
  forall|j:int| start<=j<r.unwrap() ==> #[trigger] b[j]!=0
{
 if start>=b.len(){return None;}
 let mut i=start;
 while i<b.len()
 invariant start<=i<=b.len(),forall|j:int| start<=j<i ==> #[trigger] b[j]!=0
 decreases b.len()-i
 {
  if b.get(i).copied()==Some(0){return Some(i);}
  i+=1;
 }
 None
}
}
fn err() -> i32 {
    unsafe { __errno_location().read() }
}
fn e(v: i32) {
    unsafe {
        __errno_location().write(v);
    }
}
fn reject(p: *mut c_void, n: usize) -> *mut c_void {
    if !p.is_null() {
        unsafe {
            munmap(p, n);
        }
    }
    e(2);
    BAD
}
fn read_into(fd: i32, buf: *mut u8, n: usize) -> bool {
    let mut at = 0;
    while at < n {
        let r = unsafe { read(fd, buf.add(at).cast(), n - at) };
        if r < 0 && err() == 4 {
            continue;
        }
        if r <= 0 || r as usize > n - at {
            return false;
        }
        at += r as usize;
    }
    true
}
fn snapshot(p: *const c_char) -> *mut c_void {
    let fd = unsafe { open(p, 0x80800) };
    if fd < 0 {
        return reject(ptr::null_mut(), 0);
    }
    let result = snapshot_fd(fd);
    unsafe {
        close(fd);
    }
    if result == BAD {
        e(2);
    }
    result
}
fn snapshot_fd(fd: i32) -> *mut c_void {
    let mut st = core::mem::MaybeUninit::<Stat>::zeroed();
    if unsafe { fstat(fd, st.as_mut_ptr()) } != 0 {
        return BAD;
    }
    let st = unsafe { st.assume_init() };
    if st.mode & 0xf000 != 0x8000
        || st.len < HEAD as i64
        || st.len > i64::from(u32::MAX) + HEAD as i64
    {
        return BAD;
    }
    let n = st.len as usize;
    let mut header = [0u8; HEAD];
    if !read_into(fd, header.as_mut_ptr(), HEAD) {
        return BAD;
    }
    if word(&header, 0) != Some(0xff88ff89) || !word(&header, 8).is_some_and(|b| header_size(n, b))
    {
        return BAD;
    }
    let m = unsafe { mmap(ptr::null_mut(), n + PREFIX, 3, 0x22, -1, 0) };
    if m == BAD {
        return BAD;
    }
    let p = m.cast::<u8>();
    unsafe {
        m.cast::<usize>().write(n);
        ptr::copy_nonoverlapping(header.as_ptr(), p.add(PREFIX), HEAD);
    }
    if !read_into(fd, unsafe { p.add(PREFIX + HEAD) }, n - HEAD)
        || unsafe { mprotect(m, n + PREFIX, 1) } != 0
    {
        return reject(m, n + PREFIX);
    }
    m
}
unsafe fn str_at<'a>(p: *const c_char) -> &'a [u8] {
    if p.is_null() {
        b""
    } else {
        unsafe { CStr::from_ptr(p) }.to_bytes()
    }
}
fn secure() -> bool {
    let previous = err();
    e(0);
    let flag = unsafe { __getauxval(23) };
    let failed = err() != 0;
    e(previous);
    secure_policy(flag, failed)
}
fn byte_pos(b: &[u8], c: u8) -> usize {
    let p = unsafe { memchr(b.as_ptr().cast(), i32::from(c), b.len()) };
    if p.is_null() {
        b.len()
    } else {
        p.addr() - b.as_ptr().addr()
    }
}
fn cut(b: &[u8], stops: &[u8]) -> usize {
    let mut n = b.len();
    for &c in stops {
        n = n.min(byte_pos(b, c));
    }
    n
}
fn expand(template: &[u8], name: &[u8], lang: &[u8], out: *mut u8) -> Result<usize, ()> {
    let mut i = 0;
    let mut p = 0;
    while let Some(&c) = template.get(p) {
        let literal = [c];
        let text = if c != b'%' {
            literal.as_slice()
        } else {
            p += 1;
            match template.get(p).copied() {
                Some(b'N') => name,
                Some(b'L') => lang,
                Some(b'l') => lang.get(..cut(lang, b"_.@")).unwrap_or(b""),
                Some(b't') => {
                    let tail = lang.get(cut(lang, b"_").saturating_add(1)..).unwrap_or(b"");
                    tail.get(..cut(tail, b".@")).unwrap_or(b"")
                }
                Some(b'c') => b"UTF-8",
                Some(b'%') => b"%",
                None => break,
                _ => return Err(()),
            }
        };
        if !path_room(i, text.len()) {
            return Err(());
        }
        unsafe {
            ptr::copy_nonoverlapping(text.as_ptr(), out.add(i), text.len());
        }
        i += text.len();
        p += 1;
    }
    unsafe {
        out.add(i).write(0);
    }
    Ok(i)
}
/// # Safety
/// Name is a readable NUL-terminated C string. Env and locale lifetime obey
/// their existing public C synchronization rules.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catopen(name: *const c_char, oflag: i32) -> *mut c_void {
    let n = unsafe { str_at(name) };
    if byte_pos(n, b'/') < n.len() {
        return snapshot(name);
    }
    if secure() {
        e(2);
        return BAD;
    }
    let p = unsafe { getenv(c"NLSPATH".as_ptr()) };
    if p.is_null() {
        e(2);
        return BAD;
    }
    let l = unsafe {
        if oflag != 0 {
            nl_langinfo((5 << 16) | 65535)
        } else {
            getenv(c"LANG".as_ptr())
        }
    };
    let l = unsafe { str_at(l) };
    let mut path = unsafe { str_at(p) };
    let mut buf = [0u8; PATH];
    while !path.is_empty() {
        let z = byte_pos(path, b':');
        let more = z < path.len();
        let Some(template) = path.get(..z) else {
            break;
        };
        if let Ok(i) = expand(template, n, l, buf.as_mut_ptr()) {
            if i == 0 && !more {
                break;
            }
            let k = snapshot(if i == 0 { name } else { buf.as_ptr().cast() });
            if k != BAD {
                return k;
            }
        }
        if !more {
            break;
        }
        let Some(next) = path.get(z + 1..) else {
            break;
        };
        path = next;
    }
    e(2);
    BAD
}
verus! {
#[allow(clippy::question_mark)]
fn entry(b:&[u8],set:u32,msg:u32)->(r:Option<usize>)
 ensures r.is_some() ==> r.unwrap()<b.len() &&
 (exists|i:int| r.unwrap()<=i<b.len() && #[trigger] b[i]==0)
{
 if b.len()<20{return None;}
 let body=b.len()-20;
 let Some(nsets)=word(b,4) else{return None;};
 let Some(messages)=word(b,12) else{return None;};
 let Some(strings)=word(b,16) else{return None;};
 let (nsets,messages,strings)=(nsets as usize,messages as usize,strings as usize);
 if messages>strings || strings>body || !records(messages,0,nsets){return None;}
 let Some(s)=find(b,20,nsets,set)else{return None;};
 let Some(count)=word(b,s+4)else{return None;};
 let Some(first)=word(b,s+8)else{return None;};
 let (count,first)=(count as usize,first as usize);
 let msgtable=20+messages;
 let strtable=20+strings;
 if !records(strings-messages,0,first){return None;}
 let start=msgtable+12*first;
 if !records(strtable,start,count){return None;}
 let Some(m)=find(b,start,count,msg)else{return None;};
 let Some(off)=word(b,m+8)else{return None;};
 let off=off as usize;
 if off>=body-strings{return None;}
 let at=strtable+off;
 if let Some(_end)=nul(b,at){
  assert(exists|i:int| at<=i<b.len() && #[trigger] b[i]==0) by{
   assert(b[_end as int]==0);
  }
  Some(at)
 }else{None}
}
}
/// # Safety
/// d names a live handle and is not closed during lookup or while returned
/// message pointers remain in use. Def may be passed through without reading.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catgets(
    d: *mut c_void,
    set: i32,
    msg: i32,
    def: *const c_char,
) -> *mut c_char {
    if d == BAD || d.is_null() {
        e(9);
        return def.cast_mut();
    }
    let n = unsafe { d.cast::<usize>().read() };
    let b = unsafe { slice::from_raw_parts(d.cast::<u8>().add(PREFIX), n) };
    if let Some(at) = entry(b, set as u32, msg as u32) {
        unsafe { d.cast::<u8>().add(PREFIX + at) }.cast()
    } else {
        e(42);
        def.cast_mut()
    }
}
/// # Safety
/// d is a live handle; no users may race with close or retain its pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catclose(d: *mut c_void) -> i32 {
    if d == BAD || d.is_null() {
        e(9);
        return -1;
    }
    let n = unsafe { d.cast::<usize>().read() };
    unsafe { munmap(d, n + PREFIX) };
    0
}

mod gettext;
