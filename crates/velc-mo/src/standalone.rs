#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr::null,
    slice,
};
use vstd::prelude::*;
core::arch::global_asm!(".hidden __velc_mo_valid,__velc_mo_translation");
verus! {
fn extent(n:usize,at:usize,len:usize)->(r:bool)
    ensures r==((at as int+len as int) < n as int),
{ at<n && len<n-at }
fn table_room(n:usize,at:usize,rows:usize)->(r:bool)
    ensures r==(at as int+8*rows as int<=n as int),
{
    if at>n {return false;}
    proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod((n-at) as int,8);}
    rows<=(n-at)/8
}
fn index_offset(n:usize,at:usize,count:usize,i:usize)->(r:usize)
    requires i<count,at as int+8*count<=n,
    ensures r==at as int+8*i,r as int+8<=n,
{let _=(n,count);at+8*i}
// Search interval length and progress even on the pinned legacy right edge.
fn search_mid(lo:usize,hi:usize,n:usize)->(r:usize)
    requires lo<hi<=n,
    ensures lo<=r<hi,r==lo as int+(hi-lo) as int/2,
{
    let len=hi-lo;
    proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(len as int,2); }
    let _=n;
    lo+len/2
}
fn step_search(lo:usize,hi:usize,mid:usize,left:bool,pinned:bool)->(out:(usize,usize))
    requires lo<=mid<hi,lo<hi,mid==lo as int+(hi-lo) as int/2,
    ensures lo<=out.0<=out.1<=hi,out.1-out.0<hi-lo,
        out==(if left {(lo,mid)} else if pinned && hi-lo>1 {(mid,hi)} else {((mid+1) as usize,hi)}),
{
    let len=hi-lo;
    if left {(lo,mid)} else if pinned && len>1 {
        proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(len as int,2); }
        (mid,hi)
    } else {(mid+1,hi)}
}
fn pin_room(size:usize,count:usize,src:usize,dst:usize)->(r:bool)
    ensures r==(
        count as int*4<size as int && count<size/4 && src as int+count as int*4<size as int
        && dst as int+count as int*4<size as int),
{
    if count>=size/4 {return false;}
    proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(size as int,4); }
    let rem=size-4*count;
    src<rem && dst<rem
}
}
struct Mo<'a> {
    data: &'a [u8],
    swap: bool,
    n: usize,
    src: usize,
    dst: usize,
}
impl<'a> Mo<'a> {
    fn parse(data: &'a [u8], pinned: bool) -> Option<Self> {
        let swap = match data.get(..4)? {
            [0xde, 0x12, 0x04, 0x95] => false,
            [0x95, 0x04, 0x12, 0xde] => true,
            _ if pinned => true,
            _ => return None,
        };
        let mut m = Self {
            data,
            swap,
            n: 0,
            src: 0,
            dst: 0,
        };
        if !pinned && m.word(4)? >> 16 != 0 {
            return None;
        }
        m.n = m.word(8)?;
        m.src = m.word(12)?;
        m.dst = m.word(16)?;
        if !table_room(data.len(), m.src, m.n) || !table_room(data.len(), m.dst, m.n) {
            return None;
        }
        if pinned && (m.n == 0 || !pin_room(data.len(), m.n, m.src, m.dst)) {
            return None;
        }
        if !m.src.is_multiple_of(4) || !m.dst.is_multiple_of(4) {
            return None;
        }
        Some(m)
    }
    fn word(&self, i: usize) -> Option<usize> {
        let a: [u8; 4] = self.data.get(i..i.checked_add(4)?)?.try_into().ok()?;
        Some(if self.swap {
            u32::from_be_bytes(a)
        } else {
            u32::from_le_bytes(a)
        } as usize)
    }
    fn entry(&self, table: usize, i: usize) -> Option<&'a [u8]> {
        let o = index_offset(self.data.len(), table, self.n, i);
        let (n, p) = (self.word(o)?, self.word(o + 4)?);
        if !extent(self.data.len(), p, n) || self.data.get(p + n) != Some(&0) {
            return None;
        }
        self.data.get(p..p + n + 1)
    }
    fn translation(&self, key: &[u8], pinned: bool) -> Option<&'a [u8]> {
        let (mut lo, mut hi) = (0, self.n);
        while lo < hi {
            let mid = search_mid(lo, hi, self.n);
            let k = self.entry(self.src, mid)?.split(|&b| b == 0).next()?;
            match k.cmp(key) {
                core::cmp::Ordering::Less => (lo, hi) = step_search(lo, hi, mid, false, pinned),
                core::cmp::Ordering::Greater => (lo, hi) = step_search(lo, hi, mid, true, pinned),
                core::cmp::Ordering::Equal => return self.entry(self.dst, mid),
            }
        }
        None
    }
}

fn input_ok(data: *const u8, size: usize) -> bool {
    !data.is_null() && size <= isize::MAX as usize
}
/// # Safety
/// The data must designate one live immutable contiguous byte object for size bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_mo_valid(data: *const u8, size: usize) -> bool {
    input_ok(data, size) && Mo::parse(unsafe { slice::from_raw_parts(data, size) }, false).is_some()
}
/// # Safety
/// The data and key spans must be live, read-only objects, with an independent writable size output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_mo_translation(
    data: *const u8,
    size: usize,
    key: *const u8,
    key_size: usize,
    out: *mut usize,
) -> *const u8 {
    if !input_ok(data, size) || !input_ok(key, key_size) || out.is_null() {
        return null();
    }
    let data = unsafe { slice::from_raw_parts(data, size) };
    let key = unsafe { slice::from_raw_parts(key, key_size) };
    let Some(t) = Mo::parse(data, false).and_then(|m| m.translation(key, false)) else {
        return null();
    };
    unsafe {
        out.write(t.len());
    }
    t.as_ptr()
}
/// # Safety
/// The data is a live immutable byte object of size bytes; key is a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __mo_lookup(
    data: *const c_void,
    size: usize,
    key: *const c_char,
) -> *const c_char {
    if !input_ok(data.cast(), size) || key.is_null() {
        return null();
    }
    let data = unsafe { slice::from_raw_parts(data.cast(), size) };
    let key = unsafe { CStr::from_ptr(key) }.to_bytes();
    Mo::parse(data, true)
        .and_then(|m| m.translation(key, true))
        .map_or(null(), |v| v.as_ptr().cast())
}
