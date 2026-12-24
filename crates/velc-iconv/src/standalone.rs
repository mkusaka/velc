#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};
use vstd::prelude::*;
mod name_proof;
mod pages;
use pages::PAGES;
const UTF8: u8 = 1;
const ASCII: u8 = 2;
const LATIN1: u8 = 3;
const U16BE: u8 = 4;
const U16LE: u8 = 5;
const U32BE: u8 = 6;
const U32LE: u8 = 7;
const UCSBE: u8 = 8;
const UCSLE: u8 = 9;
const WCHAR: u8 = 10;
const U16: u8 = 11;
const U32: u8 = 12;
const UCS: u8 = 13;
const BAD: usize = usize::MAX;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}
#[repr(C)]
struct State {
    packed: usize,
    fixed: u8,
}

verus! {
spec fn scalar_spec(c:u32)->bool { c<0x110000 && !(0xd800<=c<=0xdfff) }
#[allow(clippy::manual_range_contains)]
fn scalar(c:u32)->(b:bool)
 ensures b==scalar_spec(c)
{c<0x110000 && (c<0xd800 || c>0xdfff)}

fn utf8_start(b:u8)->(n:usize)
 ensures n==if b<128 {1usize}else if 194<=b<=223{2usize}
   else if 224<=b<=239{3usize}else if 240<=b<=244{4usize}else{0usize}
{if b<128{1}else if b<194{0}else if b<=223{2}else if b<=239{3}else if b<=244{4}else{0}}
fn continuation(b:u8)->(ok:bool)
 ensures ok==(128<=b<=191)
{assert((b>>6==2)==(128<=b && b<=191)) by(bit_vector);b>>6==2}

fn second(a:u8,b:u8)->(ok:bool)
 ensures ok==(128<=b<=191 && (a!=224 || b>=160) && (a!=237 || b<=159) &&
    (a!=240 || b>=144) && (a!=244 || b<=143))
{continuation(b)&&(a!=224||b>=160)&&(a!=237||b<=159)&&(a!=240||b>=144)&&(a!=244||b<=143)}

fn decode_utf8(bytes:[u8;4],n:usize)->(r:Result<(u32,usize),i32>)
 requires 1<=n<=4
 ensures r.is_ok() ==> scalar_spec(r.unwrap().0) && 1<=r.unwrap().1<=n,
         r.is_err() ==> r.unwrap_err()==22 || r.unwrap_err()==84
{
 let a=bytes[0];
 let l=utf8_start(a);
 if l==1{return Ok((a as u32,1));}
 if l==0{return Err(84);}
 if n<2{return Err(22);}
 let b=bytes[1];
 if !second(a,b){return Err(84);}
 let b=b as u32-128;
 if l==2{return Ok(((a as u32-192)*64+b,2));}
 if n<3{return Err(22);}
 let c=bytes[2];
 if !continuation(c){return Err(84);}
 let c=c as u32-128;
 if l==3{return Ok(((a as u32-224)*4096+b*64+c,3));}
 if n<4{return Err(22);}
 let d=bytes[3];
 if !continuation(d){return Err(84);}
 Ok(((a as u32-240)*262144+b*4096+c*64+d as u32-128,4))
}
fn encode_u8(c:u32)->(r:([u8;4],usize))
 requires scalar_spec(c)
 ensures r.1==if c<128{1usize}else if c<2048{2usize}else if c<65536{3usize}else{4usize},
 r.1==1 ==> r.0[0] as int==c as int,
 r.1==2 ==> 194<=r.0[0]<=223 && 128<=r.0[1]<=191 &&
   c as int==(r.0[0] as int-192)*64+r.0[1] as int-128,
 r.1==3 ==> 224<=r.0[0]<=239 && 128<=r.0[1]<=191 && 128<=r.0[2]<=191 &&
   c as int==(r.0[0] as int-224)*4096+(r.0[1] as int-128)*64+r.0[2] as int-128,
 r.1==4 ==> 240<=r.0[0]<=244 && 128<=r.0[1]<=191 && 128<=r.0[2]<=191 && 128<=r.0[3]<=191
   && c as int==(r.0[0] as int-240)*262144+(r.0[1] as int-128)*4096+(r.0[2] as int-128)*64+r.0[3] as int-128
{
 let b0=(c%64) as u8;
 let q=c/64;
 let b1=(q%64) as u8;
 let h=q/64;
 let b2=(h%64) as u8;
 let top=h/64;
 proof {
  vstd::arithmetic::div_mod::lemma_fundamental_div_mod(c as int,64);
  vstd::arithmetic::div_mod::lemma_fundamental_div_mod(q as int,64);
  vstd::arithmetic::div_mod::lemma_fundamental_div_mod(h as int,64);
 }
 if c<128 {([c as u8,0,0,0],1)}
 else if c<2048 {([192+q as u8,128+b0,0,0],2)}
 else if c<65536 {([224+h as u8,128+b1,128+b0,0],3)}
 else {([240+top as u8,128+b2,128+b1,128+b0],4)}
}
#[allow(clippy::question_mark)]
fn first_byte(t:&[u32],c:u32)->(r:Option<u8>)
 requires t.len()<=256
 ensures match r {
    Some(i)=>(i as usize)<t.len() && t@[i as int]==c &&
        forall|j:int| 0<=j<i as int ==> #[trigger] t@[j]!=c,
    None=>forall|i:int|0<=i<t.len() ==> #[trigger] t@[i]!=c,
 }
{
 let mut i=0;
 while i<t.len()
 invariant i<=t.len()<=256, forall|j:int| 0<=j<i ==> #[trigger] t@[j]!=c,
 decreases t.len()-i
 {
    let Some(v)=t.get(i) else{return None;};
    if *v==c{return Some(i as u8);}
    i+=1;
 }
 None
}
fn word16(a:u8,b:u8,le:bool)->(r:u32)
 ensures r<=65535,
 r as int==if le {b as int*256+a as int}else{a as int*256+b as int}
{if le {b as u32*256+a as u32}else{a as u32*256+b as u32}}
fn pair(hi:u32,lo:u32)->(c:u32)
 requires 0xd800<=hi<=0xdbff,0xdc00<=lo<=0xdfff
 ensures scalar_spec(c),0x10000<=c,
 c as int==0x10000+(hi as int-0xd800)*1024+(lo as int-0xdc00)
{0x10000+(hi-0xd800)*1024+(lo-0xdc00)}
fn split_pair(c:u32)->(p:(u32,u32))
 requires 0x10000<=c<0x110000
 ensures 0xd800<=p.0<=0xdbff,0xdc00<=p.1<=0xdfff,
 c as int==0x10000+(p.0 as int-0xd800)*1024+(p.1 as int-0xdc00)
{
 let v=c-0x10000;
 proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod(v as int,1024);}
 (0xd800+v/1024,0xdc00+v%1024)
}
fn budget(left:usize,used:usize,room:usize,out:usize)->(r:Option<(usize,usize)>)
 ensures r.is_some()==(used<=left && out<=room),
 r.is_some() ==> r.unwrap().0 as int+used as int==left as int && r.unwrap().1 as int+out as int==room as int
{if used<=left && out<=room {Some((left-used,room-out))}else{None}}
fn substituted(c:u32,limit:u32)->(r:(u8,bool))
 requires limit<=255
 ensures r.1==(c>limit),r.0 as int==if c>limit {42int}else{c as int}
{if c>limit {(42,true)}else{(c as u8,false)}}
fn ucs_scalar(c:u32)->(r:u32)
 ensures r<=65535,r==if c>=65536 {0xfffdu32}else{c}
{if c>=65536 {0xfffd}else{c}}
#[allow(clippy::manual_range_contains)]
fn page_slot(id:u8)->(p:Option<usize>)
 ensures p.is_some()==(14<=id<=22),p.is_some() ==> p.unwrap()<9 && p.unwrap() as int==id as int-14
{if id<14 || id>22 {None}else{Some((id-14) as usize)}}
fn bom16(c:u32,ucs:bool)->(r:(u8,usize))
 ensures r.1==if c==0xfeff||c==0xfffe{2usize}else{0usize},
 r.0==if ucs {if c==0xfffe{9u8}else{8u8}}else{if c==0xfffe{5u8}else{4u8}}
{
 (if ucs {if c==0xfffe{9}else{8}}else{if c==0xfffe{5}else{4}},
  if c==0xfeff||c==0xfffe{2}else{0})
}
fn bom32(c:u32)->(r:(u8,usize))
 ensures r.0==if c==0xfffe0000 {7u8}else{6u8},
 r.1==if c==0xfffe0000||c==0xfeff{4usize}else{0usize}
{(if c==0xfffe0000{7}else{6},if c==0xfffe0000||c==0xfeff{4}else{0})}
}

fn errs(e: i32) -> usize {
    unsafe { __errno_location().write(e) };
    BAD
}
fn kind(name: &[u8]) -> Option<u8> {
    if name.is_empty() {
        return Some(UTF8);
    }
    let names: &[(&[u8], u8)] = &[
        (b"utf8", UTF8),
        (b"char", UTF8),
        (b"wchart", WCHAR),
        (b"ucs2be", UCSBE),
        (b"ucs2le", UCSLE),
        (b"ucs2", UCS),
        (b"utf16be", U16BE),
        (b"utf16le", U16LE),
        (b"utf16", U16),
        (b"utf32be", U32BE),
        (b"ucs4be", U32BE),
        (b"utf32le", U32LE),
        (b"ucs4le", U32LE),
        (b"utf32", U32),
        (b"ucs4", U32),
        (b"ascii", ASCII),
        (b"usascii", ASCII),
        (b"iso646", ASCII),
        (b"iso646us", ASCII),
        (b"iso88591", LATIN1),
        (b"latin1", LATIN1),
        (b"iso88592", 14),
        (b"iso88594", 15),
        (b"iso88595", 16),
        (b"iso88599", 17),
        (b"iso885910", 18),
        (b"iso885913", 19),
        (b"iso885914", 20),
        (b"iso885915", 21),
        (b"iso885916", 22),
    ];
    name_proof::canonical(names, name)
}
fn generic(k: u8) -> bool {
    matches!(k, U16 | U32 | UCS)
}
#[unsafe(no_mangle)]
/// # Safety
/// Both names are readable C strings.
pub unsafe extern "C" fn iconv_open(to: *const c_char, from: *const c_char) -> *mut c_void {
    let to = kind(unsafe { CStr::from_ptr(to) }.to_bytes());
    let from = kind(unsafe { CStr::from_ptr(from) }.to_bytes());
    let (Some(to), Some(from)) = (to, from) else {
        return ptr::without_provenance_mut(errs(22));
    };
    let code = name_proof::packed(from, to);
    if !generic(from) {
        return ptr::without_provenance_mut(code);
    }
    let s = unsafe { malloc(core::mem::size_of::<State>()) }.cast::<State>();
    if s.is_null() {
        return ptr::without_provenance_mut(BAD);
    }
    unsafe {
        s.write(State {
            packed: code,
            fixed: 0,
        })
    };
    s.cast()
}
#[unsafe(no_mangle)]
/// # Safety
/// Descriptor must be valid and no longer in concurrent use.
pub unsafe extern "C" fn iconv_close(cd: *mut c_void) -> i32 {
    match name_proof::close_kind(cd.addr()) {
        0 => {
            errs(9);
            return -1;
        }
        1 => unsafe { free(cd) },
        _ => {}
    }
    0
}

fn decode(bytes: [u8; 4], avail: usize, from: u8) -> Result<(u32, usize), i32> {
    if from == UTF8 {
        return decode_utf8(bytes, avail);
    }
    let [a, b, c, d] = bytes;
    if from == LATIN1 {
        return Ok((a as u32, 1));
    }
    if from == ASCII {
        return if a < 128 { Ok((a as u32, 1)) } else { Err(84) };
    }
    if let Some(p) = page_slot(from) {
        // page_slot proves p<9; a originates in a single byte.
        let c = unsafe { *PAGES.get_unchecked(p).get_unchecked(a as usize) };
        return if scalar(c) { Ok((c, 1)) } else { Err(84) };
    }
    if matches!(from, U32LE | U32BE | WCHAR) {
        if avail < 4 {
            return Err(22);
        }
        let c = if from == U32BE {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        };
        return if scalar(c) { Ok((c, 4)) } else { Err(84) };
    }
    if avail < 2 {
        return Err(22);
    }
    let little = matches!(from, U16LE | UCSLE);
    let hi = word16(a, b, little);
    if scalar(hi) {
        return Ok((hi, 2));
    }
    if matches!(from, UCSLE | UCSBE) || hi >= 0xdc00 {
        return Err(84);
    }
    if avail < 4 {
        return Err(22);
    }
    let lo = word16(c, d, little);
    if !(0xdc00..=0xdfff).contains(&lo) {
        return Err(84);
    }
    Ok((pair(hi, lo), 4))
}
fn encode(c: u32, to: u8) -> ([u8; 4], usize, bool) {
    match to {
        UTF8 => {
            let (b, n) = encode_u8(c);
            (b, n, false)
        }
        ASCII | LATIN1 => {
            let (b, s) = substituted(c, if to == ASCII { 127 } else { 255 });
            ([b, 0, 0, 0], 1, s)
        }
        WCHAR | U32LE => (c.to_le_bytes(), 4, false),
        U32 | U32BE => (c.to_be_bytes(), 4, false),
        U16 | U16BE | U16LE | UCS | UCSBE | UCSLE => {
            let little = matches!(to, U16LE | UCSLE);
            let bytes = |v: u32| {
                if little {
                    (v as u16).to_le_bytes()
                } else {
                    (v as u16).to_be_bytes()
                }
            };
            if matches!(to, UCS | UCSBE | UCSLE) || c <= 65535 {
                let [a, b] = bytes(if matches!(to, UCS | UCSBE | UCSLE) {
                    ucs_scalar(c)
                } else {
                    c
                });
                ([a, b, 0, 0], 2, false)
            } else {
                let (hi, lo) = split_pair(c);
                let [a, b] = bytes(hi);
                let [e, f] = bytes(lo);
                ([a, b, e, f], 4, false)
            }
        }
        _ => {
            if let Some(p) = page_slot(to) {
                let table = unsafe { PAGES.get_unchecked(p) };
                if table.get(c as usize) == Some(&c) {
                    return ([c as u8, 0, 0, 0], 1, false);
                }
                if let Some(pos) = first_byte(table, c) {
                    return ([pos, 0, 0, 0], 1, false);
                }
            }
            ([42, 0, 0, 0], 1, true)
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// Valid descriptor, exclusive state, valid outer pointer slots, readable/writable buffers.
/// Active source and destination may only overlap when committed output does not overwrite
/// still-unconsumed input.
pub unsafe extern "C" fn iconv(
    cd: *mut c_void,
    input: *mut *mut c_char,
    il: *mut usize,
    output: *mut *mut c_char,
    ol: *mut usize,
) -> usize {
    if input.is_null() || unsafe { input.read() }.is_null() || unsafe { il.read() } == 0 {
        return 0;
    }
    if cd.is_null() || cd.addr() == BAD {
        return errs(9);
    }
    let state = if cd.addr() & 1 == 0 {
        cd.cast::<State>()
    } else {
        ptr::null_mut()
    };
    let code = if state.is_null() {
        cd.addr()
    } else {
        unsafe { (*state).packed }
    };
    let mode = (code >> 8) as u8;
    let to = ((code >> 1) & 127) as u8;
    let mut substitutions = 0usize;
    loop {
        let remaining = unsafe { il.read() };
        if remaining == 0 {
            return substitutions;
        }
        let p = unsafe { input.read() };
        let mut bytes = [0u8; 4];
        let avail = remaining.min(4);
        unsafe { ptr::copy_nonoverlapping(p.cast(), bytes.as_mut_ptr(), avail) };
        let from = if generic(mode) {
            let fixed = unsafe { (*state).fixed };
            if fixed != 0 {
                fixed
            } else {
                let width = if mode == U32 { 4 } else { 2 };
                if avail < width {
                    return errs(22);
                }
                let (fixed, skip) = if mode == U32 {
                    bom32(u32::from_be_bytes(bytes))
                } else {
                    bom16(word16(bytes[0], bytes[1], false), mode == UCS)
                };
                unsafe {
                    (*state).fixed = fixed;
                }
                if skip != 0 {
                    let Some((new, _)) = budget(remaining, skip, 0, 0) else {
                        return errs(22);
                    };
                    unsafe {
                        input.write(p.add(skip));
                        il.write(new);
                    }
                    continue;
                }
                fixed
            }
        } else {
            mode
        };
        let (scalar, used) = match decode(bytes, avail, from) {
            Ok(pair) => pair,
            Err(e) => return errs(e),
        };
        let (encoded, written, replaced) = encode(scalar, to);
        if output.is_null() || ol.is_null() {
            return errs(7);
        }
        let Some((left, room)) = budget(remaining, used, unsafe { ol.read() }, written) else {
            return errs(7);
        };
        let dst = unsafe { output.read() };
        if dst.is_null() {
            return errs(7);
        }
        unsafe {
            ptr::copy_nonoverlapping(encoded.as_ptr(), dst.cast::<u8>(), written);
            input.write(p.add(used));
            il.write(left);
            output.write(dst.add(written));
            ol.write(room);
        }
        substitutions += usize::from(replaced);
    }
}
