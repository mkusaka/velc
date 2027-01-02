//! Wide C input backed by the original wchar_t window; no translated buffer
//! and no allocation proportional to an input's valid length.
#[cfg(not(velc_fp_exact_ieee))]
use super::binary80::NativeHex80;
#[cfg(verus_keep_ghost)]
use super::dec_byte;
use super::{
    __errno_location, CompactSource, End, F, F32, F64, Units,
    binary80::{Result80, convert_source80},
    conversion, digit, feraiseexcept, lower,
};
use vstd::prelude::*;

verus! {
pub open spec fn projected(c:i32)->u8 { if c<128 {c as u8}else{b'@'} }

fn project(c:i32)->(r:u8)
    ensures r==projected(c),
{if c<128 {c as u8}else{b'@'}}

fn unit(s:&[i32],i:usize)->(r:u8)
    ensures r==if i<s@.len(){projected(s@[i as int])}else{0},
{
    if let Some(c)=s.get(i){project(*c)}else{0}
}

fn wide_prefix(s:&[i32],start:usize,word:&[u8])->(r:usize)
    requires start<=s@.len(),
    ensures r<=word@.len(),start+r<=s@.len(),
        forall|i:int|0<=i<r ==> super::ascii_lower(projected(#[trigger] s@[start+i]))==word@[i],
        r<word@.len()&&start+r<s@.len() ==> super::ascii_lower(projected(s@[start+r]))!=word@[r as int],
{
    let mut n=0;
    while n<word.len()&&n<s.len()-start
        invariant start<=s@.len(),n<=word@.len(),start+n<=s@.len(),
            forall|i:int|0<=i<n ==> super::ascii_lower(projected(#[trigger] s@[start+i]))==word@[i],
        decreases word@.len()-n,
    {
        if lower(unit(s,start+n))!=word[n] {return n;}
        n+=1;
    }
    n
}

spec fn wide_magnitude(s:Seq<i32>,start:int,end:int)->int
    decreases end-start
{
    if end<=start{0}else{10*wide_magnitude(s,start,end-1)+projected(s[end-1]) as int-48}
}

fn wide_exp(s:&[i32],start:usize)->(r:(i64,usize))
    requires start<=s@.len(),
    ensures start<=r.1<=s@.len(),
        r.1<s@.len() ==> !dec_byte(projected(s@[r.1 as int])),
        forall|i:int|start<=i<r.1 ==> dec_byte(projected(#[trigger] s@[i])),
        r.0==if wide_magnitude(s@,start as int,r.1 as int)>0x1_0000_0000int
            {0x1_0000_0000int}else{wide_magnitude(s@,start as int,r.1 as int)},
{
    let mut i=start;
    let mut value=0i64;
    while i<s.len()
        invariant start<=i<=s@.len(),
            forall|j:int|start<=j<i ==> dec_byte(projected(#[trigger] s@[j])),
            wide_magnitude(s@,start as int,i as int)>=0,
            0<=value<=0x1_0000_0000i64,
            value==if wide_magnitude(s@,start as int,i as int)>0x1_0000_0000int
                {0x1_0000_0000int}else{wide_magnitude(s@,start as int,i as int)},
        decreases s@.len()-i,
    {
        let c=unit(s,i);
        let d=digit(c);
        if d>=10 {return (value,i);}
        assert(dec_byte(c));
        assert(wide_magnitude(s@,start as int,i+1)==10*wide_magnitude(s@,start as int,i as int)+d);
        let w=10*value+d as i64;
        value=if w>0x1_0000_0000i64{0x1_0000_0000i64}else{w};
        i+=1;
    }
    (value,i)
}

fn project_end(skip:usize,used:usize,len:usize)->(r:usize)
    ensures
        r<=len,
        r==if used!=0 && skip as int+used<=len {skip as int+used}else{0},
{
    if used==0 || skip>len || used>len-skip {0}else{skip+used}
}
}

impl Units for [i32] {
    #[inline(always)]
    fn compact_source(&self) -> CompactSource<'_> {
        CompactSource::Wide(self)
    }
    #[inline(always)]
    fn len_units(&self) -> usize {
        self.len()
    }
    #[inline(always)]
    fn get_byte(&self, i: usize) -> u8 {
        unit(self, i)
    }
    #[inline(always)]
    fn match_prefix(&self, start: usize, word: &[u8]) -> usize {
        wide_prefix(self, start, word)
    }
    #[inline(always)]
    fn exponent_of(&self, start: usize) -> (i64, usize) {
        wide_exp(self, start)
    }
    #[inline(always)]
    fn section(&self, start: usize, end: usize) -> &Self {
        self.get(start..end).unwrap_or(&[])
    }
}

unsafe extern "C" {
    fn wcslen(s: *const i32) -> usize;
    fn iswspace(c: u32) -> i32;
}
const _: () = {
    assert!(core::mem::size_of::<i32>() == 4);
    assert!(core::mem::align_of::<i32>() == 4);
};

fn trim(mut s: &[i32]) -> (&[i32], usize) {
    let mut used = 0;
    while let Some((&head, tail)) = s.split_first() {
        if unsafe { iswspace(head as u32) } == 0 {
            break;
        }
        s = tail;
        used += 1;
    }
    (s, used)
}

unsafe fn view<'a>(p: *const i32) -> &'a [i32] {
    unsafe { core::slice::from_raw_parts(p, wcslen(p)) }
}
unsafe fn set_end(base: *const i32, end: *mut *mut i32, len: usize, skip: usize, used: usize) {
    if !end.is_null() {
        unsafe {
            end.write(base.wrapping_add(project_end(skip, used, len)).cast_mut());
        }
    }
}
/// The slot of `trimmed`, a suffix of the wide string.
fn wide_end(trimmed: &[i32], p: *mut *mut i32) -> End {
    End {
        slot: p.cast(),
        base: trimmed.as_ptr() as usize,
        unit: 4,
    }
}
unsafe fn cv(s: *const i32, p: *mut *mut i32, f: F) -> u64 {
    let all = unsafe { view(s) };
    let (trimmed, skip) = trim(all);
    let (bits, used) = conversion::<false>(trimmed, f, false, true, wide_end(trimmed, p));
    unsafe {
        set_end(s, p, all.len(), skip, used);
    }
    bits
}

/// # Safety
/// Valid terminated LP64 wchar_t string and optional aligned end pointer.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcstod(s: *const i32, p: *mut *mut i32) -> f64 {
    f64::from_bits(unsafe { cv(s, p, F64) })
}
/// # Safety
/// See wcstod.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcstof(s: *const i32, p: *mut *mut i32) -> f32 {
    f32::from_bits(unsafe { cv(s, p, F32) } as u32)
}
/// # Safety
/// See wcstod. Private ST0 bridge returns two integer ABI registers.
/// In the default build `hex` is the writable record of the assembly caller, as in `__velc_strtold80`.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_wcstold80(
    s: *const i32,
    p: *mut *mut i32,
    #[cfg(not(velc_fp_exact_ieee))] hex: *mut NativeHex80,
) -> Result80 {
    let all = unsafe { view(s) };
    let (trimmed, skip) = trim(all);
    let done = unsafe {
        convert_source80(
            trimmed,
            #[cfg(not(velc_fp_exact_ieee))]
            wide_end(trimmed, p),
            #[cfg(not(velc_fp_exact_ieee))]
            hex,
        )
    };
    let (bits, e, used, flags) = match done {
        Ok(done) => done,
        Err(bits) => return bits,
    };
    if flags != 0 {
        unsafe {
            feraiseexcept(flags);
        }
    }
    if e != 0 {
        unsafe {
            __errno_location().write(e);
        }
    }
    unsafe {
        set_end(s, p, all.len(), skip, used);
    }
    bits
}
