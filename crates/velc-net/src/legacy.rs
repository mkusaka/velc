//! musl v1.2.6 legacy IPv4 representation and numbers-and-dots conversion.
//! On the initial Linux AMD64 ABI a by-value struct in_addr is one u32.
use core::{arch::global_asm, ffi::c_char, ptr};
use vstd::prelude::*;
unsafe extern "C" {
    fn strtoul(p: *const c_char, end: *mut *mut c_char, base: i32) -> u64;
}
global_asm!(
    ".hidden __inet_aton",
    ".weak inet_aton",
    ".set inet_aton,__inet_aton"
);
verus! {
#[inline(always)]
fn unpack_addr(i:usize, a:[u64;4])->(r:[u64;4])
 requires i<4,
 ensures
 r[0]==if i==0 {a[0]>>24} else {a[0]},
 r[1]==if i==0 {(a[0]>>16)&255} else if i==1 {a[1]>>16} else {a[1]},
 r[2]==if i==0 {(a[0]>>8)&255} else if i==1 {(a[1]>>8)&255} else if i==2 {a[2]>>8} else {a[2]},
 r[3]==if i==3 {a[3]} else {a[i as int]&255},
 {match i {0=>[a[0]>>24,(a[0]>>16)&255,(a[0]>>8)&255,a[0]&255],
 1=>[a[0],a[1]>>16,(a[1]>>8)&255,a[1]&255],
 2=>[a[0],a[1],a[2]>>8,a[2]&255],_=>a}}
#[inline(always)]
fn octet(v:u64)->(o:Option<u8>)
 ensures match o {Some(o)=>v==o as u64 && v<=255,None=>v>255},
 {if v<=255 {Some(v as u8)}else{None}}
#[inline(always)]
fn put_prefix(a:[u64;4])->(p:([u8;4],usize))
 ensures p.1<=4,
  forall|k:int| 0<=k<p.1 ==> #[trigger] a[k]<=255 && p.0[k] as u64==a[k],
  p.1<4 ==> a[p.1 as int]>255,
  (p.1==4) <==> forall|k:int| 0<=k<4 ==> a[k]<=255,
{
 let mut bytes=[0u8;4];let mut n:usize=0;
 while n<4
  invariant n<=4, forall|k:int| 0<=k<n ==> #[trigger] a[k]<=255 && bytes[k] as u64==a[k],
  decreases 4-n,
 {
   match octet(a[n]) {Some(v)=>{bytes[n]=v;n+=1;},None=>{return (bytes,n);}}
 }
 (bytes,n)
}
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn lex_accept(first:u8, consumed:bool, next:u8)->(ok:bool)
 ensures ok == (consumed && (next==0 || next==46) && 48<=first<=57),
{consumed && (next==0 || next==b'.') && b'0'<=first && first<=b'9'}
#[inline(always)]
fn class_pair(h:u32)->(out:(u32,u32))
 ensures out.0==if h>>24<128 {h>>24}else if h>>24<192 {h>>16}else{h>>8},
 out.1==if h>>24<128 {h&0xffffff}else if h>>24<192 {h&0xffff}else{h&255},
 {if h>>24<128 {(h>>24,h&0xffffff)}else if h>>24<192 {(h>>16,h&0xffff)}else{(h>>8,h&255)}}
#[inline(always)]
fn class_join(n:u32,h:u32)->(r:u32)
 ensures r==h|(if n<256 {n<<24}else if n<65536 {n<<16}else{n<<8}),
 {h|(if n<256 {n<<24}else if n<65536 {n<<16}else{n<<8})}
}
/// # Safety
/// Valid readable NUL-terminated input and four writable bytes for the result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __inet_aton(mut s: *const c_char, d: *mut u8) -> i32 {
    let mut a = [0u64; 4];
    for i in 0..4 {
        let mut z = ptr::null_mut();
        let v = unsafe { strtoul(s, &mut z, 0) };
        let next = unsafe { *z } as u8;
        if !lex_accept((unsafe { *s }) as u8, !ptr::eq(z, s), next) {
            return 0;
        }
        a[i] = v;
        if next == 0 {
            let (bytes, n) = put_prefix(unpack_addr(i, a));
            unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), d, n) };
            return i32::from(n == 4);
        }
        s = unsafe { z.add(1) };
    }
    0
}
/// # Safety
/// The argument denotes a readable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inet_addr(s: *const c_char) -> u32 {
    let mut out = u32::MAX;
    if unsafe { __inet_aton(s, ptr::addr_of_mut!(out).cast()) } == 0 {
        u32::MAX
    } else {
        out
    }
}
/// # Safety
/// The argument denotes a readable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inet_network(s: *const c_char) -> u32 {
    super::checks::swap32(unsafe { inet_addr(s) })
}
static mut NTOA: [c_char; 16] = [0; 16];
/// The legacy buffer is shared even among distinct calls; copy before reuse.
#[unsafe(no_mangle)]
pub extern "C" fn inet_ntoa(in_addr: u32) -> *mut c_char {
    let p = ptr::addr_of_mut!(NTOA).cast();
    unsafe { super::ip::inet_ntop(2, ptr::addr_of!(in_addr).cast(), p, 16) };
    p
}
#[unsafe(no_mangle)]
pub extern "C" fn inet_makeaddr(n: u32, h: u32) -> u32 {
    class_join(n, h)
}
#[unsafe(no_mangle)]
pub extern "C" fn inet_lnaof(h: u32) -> u32 {
    class_pair(h).1
}
#[unsafe(no_mangle)]
pub extern "C" fn inet_netof(h: u32) -> u32 {
    class_pair(h).0
}
