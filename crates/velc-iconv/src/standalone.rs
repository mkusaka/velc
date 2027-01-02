#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};
use vstd::prelude::*;
mod cells;
use velc_base::errno;
use velc_base::heap;
mod name_proof;
mod pages;
use cells::*;
use pages::PAGES;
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
const SJIS: u8 = 14;
const EUCJP: u8 = 15;
const ISO2022JP: u8 = 16;
// musl converts only from the rest of these.
const GB18030: u8 = 17;
const GBK: u8 = 18;
const GB2312: u8 = 19;
const BIG5: u8 = 20;
const EUCKR: u8 = 21;
const BAD: usize = usize::MAX;
verus! {
const UTF8: u8 = 1;
const ASCII: u8 = 2;
const LATIN1: u8 = 3;
#[repr(C)]
struct State {
    packed: usize,
    /// The byte order once it is known, or the set that ISO-2022-JP is in.
    fixed: u8,
}
global layout State is size==16, align==8;

/// A descriptor in memory of its own, or null.
#[inline(always)]
fn descriptor(code: usize)->(r: *mut State)
{
    let (at,Tracked(_one))=heap::boxed(State{packed:code,fixed:0});
    at
}
#[inline(always)]
fn closed(cd: *mut State, Tracked(one): Tracked<heap::One<State>>)
    requires cd@.addr!=0, one.at(cd),
{
    let tracked (bytes, right) = heap::unboxed(cd, one);
    // SAFETY: the whole block, which `boxed` made.
    unsafe { heap::checked_release(cd, Ghost(heap::width::<State>()), Tracked(bytes), Tracked(right)) };
}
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
#[derive(Clone, Copy)]
enum Page<'a> {
    Upper(&'a [u16;128]),
    Full(&'a [u16;256]),
}
spec fn page_value(t:Page<'_>,a:u8)->u16 {
    match t {
        Page::Upper(upper)=>if a<128 {a as u16} else {upper@[a as int-128]},
        Page::Full(full)=>full@[a as int],
    }
}
#[inline(always)]
fn page_char(t:Page<'_>,a:u8)->(r:u16)
    ensures r==page_value(t,a),
{
    match t {
        Page::Upper(upper)=>if a<128 {a as u16} else {
            assert(a&127 == sub(a,128u8) && (a&127)<128) by(bit_vector) requires a>=128;
            upper[(a&127) as usize]
        },
        Page::Full(full)=>full[a as usize],
    }
}
#[allow(clippy::question_mark)]
fn first_byte(t:&[u16],c:u32)->(r:Option<u8>)
 requires t.len()<=256
 ensures match r {
    Some(i)=>(i as usize)<t.len() && t@[i as int] as u32==c &&
        forall|j:int| 0<=j<i as int ==> #[trigger] t@[j] as u32!=c,
    None=>forall|i:int|0<=i<t.len() ==> #[trigger] t@[i] as u32!=c,
 }
{
 let mut i=0;
 while i<t.len()
 invariant i<=t.len()<=256, forall|j:int| 0<=j<i ==> #[trigger] t@[j] as u32!=c,
 decreases t.len()-i
 {
    let Some(v)=t.get(i) else{return None;};
    if *v as u32==c{return Some(i as u8);}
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
// A single-byte source has no state. The low byte holds the target and the tag.
#[inline(always)]
fn direct_source(code:usize)->(r:Option<u8>)
 ensures ({
    let from=(code>>8) as u8;
    r==if code&1==1 && ((code>>1)&127)==UTF8 as usize &&
        (from==LATIN1 || from==ASCII || from>=32) {Some(from)} else {None}
 })
{
 let from=(code>>8) as u8;
 assert((code as u8==3)==(code&1==1 && ((code>>1)&127)==1)) by(bit_vector);
 if code as u8==3 && (from==LATIN1 || from==ASCII || from>=32) {Some(from)} else {None}
}
#[inline(always)]
fn single_byte(a:u8,mode:u8,page:Option<Page<'_>>)->(r:Option<u16>)
 ensures r.is_some() ==> scalar_spec(r.unwrap() as u32),
         match page {
             Some(t) => {
                 let c=page_value(t,a);
                 r==if (c!=0 || a==0) && scalar_spec(c as u32) {Some(c)} else {None}
             },
             None => r==if mode==LATIN1 || (mode==ASCII && a<128) || a==0 {Some(a as u16)} else {None},
         }
{
 let c=match page {
     Some(table)=>page_char(table,a),
     None=>if mode==LATIN1 || (mode==ASCII && a<128) {a as u16} else {0},
 };
 if (c==0 && a!=0) || !scalar(c as u32) {None} else {Some(c)}
}
#[inline(always)]
fn direct(c:u16,left:usize,room:usize)->(r:Option<([u8;4],usize,usize,usize)>)
 requires left>0, scalar_spec(c as u32)
 ensures r.is_some()==(room>=if c<128 {1int}else if c<2048 {2int}else{3int}),
         r.is_some() ==> ({
             let (b,n,l,m)=r.unwrap();
             l as int+1==left && m as int+n as int==room &&
             n==(if c<128 {1usize}else if c<2048 {2usize}else{3usize}) &&
             (n==1 ==> b[0] as int==c as int) &&
             (n==2 ==> 194<=b[0]<=223 && 128<=b[1]<=191 &&
                 c as int==(b[0] as int-192)*64+b[1] as int-128) &&
             (n==3 ==> 224<=b[0]<=239 && 128<=b[1]<=191 && 128<=b[2]<=191 &&
                 c as int==(b[0] as int-224)*4096+(b[1] as int-128)*64+b[2] as int-128)
         })
{
 let (bytes,n)=encode_u8(c as u32);
 if n>room {None} else {Some((bytes,n,left-1,room-n))}
}
fn substituted(c:u32,limit:u32)->(r:(u8,bool))
 requires limit<=255
 ensures r.1==(c>limit),r.0 as int==if c>limit {42int}else{c as int}
{if c>limit {(42,true)}else{(c as u8,false)}}
fn ucs_scalar(c:u32)->(r:u32)
 ensures r<=65535,r==if c>=65536 {0xfffdu32}else{c}
{if c>=65536 {0xfffd}else{c}}
fn page_slot(id:u8)->(p:Option<usize>)
 ensures p.is_some()==(32<=id),p.is_some() ==> p.unwrap() as int==id as int-32
{if id<32 {None}else{Some((id-32) as usize)}}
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

fn legacy_page(id: u8) -> Option<Page<'static>> {
    let p = page_slot(id)?;
    if p == PAGES.len() {
        Some(Page::Full(&pages::IBM1047))
    } else {
        PAGES.get(p).map(Page::Upper)
    }
}

fn find_byte(t: Page<'_>, c: u32) -> Option<u8> {
    match t {
        Page::Upper(_) if c < 128 => Some(c as u8),
        Page::Upper(upper) => first_byte(upper, c).map(|b| b | 128),
        Page::Full(full) => first_byte(full, c),
    }
}

fn errs(e: i32) -> usize {
    errno::set_errno(e);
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
    ];
    name_proof::canonical(names, name).or_else(|| name_proof::canonical(&pages::NAMES, name))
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
    if matches!(to, GB18030 | GBK | GB2312 | BIG5 | EUCKR) {
        return ptr::without_provenance_mut(errs(22));
    }
    let code = name_proof::packed(from, to);
    if !generic(from) && from != ISO2022JP {
        return ptr::without_provenance_mut(code);
    }
    let s = descriptor(code);
    if s.is_null() {
        return ptr::without_provenance_mut(BAD);
    }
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
        // The promise of the C caller: a descriptor of `iconv_open` that is closed once.
        1 => closed(cd.cast(), Tracked::assume_new()),
        _ => {}
    }
    0
}

/// What the next bytes of the input are.
enum Text {
    Char(u32),
    /// HKSCS has four characters that are two in Unicode.
    Pair(u32, u32),
    /// Another set of ISO-2022-JP.
    Shift(u8),
}
/// A character that a table has, whose empty cells are zero.
fn listed(c: u32) -> Result<u32, i32> {
    if c == 0 { Err(84) } else { Ok(c) }
}
fn cell<const W: usize>(table: &[[u16; W]], at: Option<(usize, usize)>) -> Result<u32, i32> {
    let (row, column) = at.ok_or(84)?;
    listed(
        table
            .get(row)
            .and_then(|r| r.get(column))
            .map_or(0, |&c| c.into()),
    )
}
#[inline(always)]
fn jis_decode(at: Option<(usize, usize)>) -> Result<u32, i32> {
    cell(
        &pages::JIS0208,
        at.map(|(row, column)| (jis_dense(row), column)),
    )
}
/// The character `n` places after `first`, not counting the ones in `table`.
fn unlisted<const W: usize>(table: &[[u16; W]], first: u32, n: u32, surrogates: bool) -> u32 {
    let (mut low, mut last) = (first, first + n);
    while low <= last {
        let new = low..=last;
        let mut more = 0;
        for c in table.as_flattened() {
            more += u32::from(new.contains(&u32::from(*c)));
        }
        if surrogates {
            more += (last + 1).clamp(0xd800, 0xe000) - low.clamp(0xd800, 0xe000);
        }
        low = last + 1;
        last += more;
    }
    last
}
fn decode_wide(bytes: [u8; 4], avail: usize, from: u8, set: u8) -> Result<(Text, usize), i32> {
    let [a, b, _, _] = bytes;
    let char = |c: u32, n: usize| Ok((Text::Char(c), n));
    if from == ISO2022JP {
        if a >= 128 {
            return Err(84);
        }
        if a == 27 {
            if avail < 3 {
                return Err(22);
            }
            return shift_set(b, bytes[2]).map_or(Err(84), |s| Ok((Text::Shift(s), 3)));
        }
        return match set {
            1 if a == b'\\' => char(0xa5, 1),
            1 if a == b'~' => char(0x203e, 1),
            2 | 3 if avail < 2 => Err(22),
            2 | 3 => char(jis_decode(grid(a, b, 0x21, 84, 94))?, 2),
            4 => kana(a).map_or(Err(84), |c| char(c, 1)),
            _ => char(a.into(), 1),
        };
    }
    if a < 128 {
        return char(a.into(), 1);
    }
    match from {
        SJIS if (0xa1..=0xdf).contains(&a) => return char(u32::from(a) + 0xfec0, 1),
        GB2312 if a < 0xa1 => return Err(84),
        GBK if a == 128 => return char(0x20ac, 1),
        GB18030 | GBK | GB2312 if a == 128 || a == 255 => return Err(84),
        _ => {}
    }
    if avail < 2 {
        return Err(22);
    }
    let c = match from {
        SJIS => jis_decode(sjis_cell(a, b))?,
        EUCJP if a == 0x8e => {
            if !(0xa1..=0xdf).contains(&b) {
                return Err(84);
            }
            u32::from(b) + 0xfec0
        }
        EUCJP => jis_decode(grid(a, b, 0xa1, 84, 94))?,
        BIG5 => {
            let column = big5_column(b).ok_or(84)?;
            if (0xa1..0xfa).contains(&a) {
                let c = cell(&pages::BIG5, Some(((a - 0xa1).into(), column)))?;
                // Three characters after U+FFFF.
                let high = a == 0xc8 && matches!(b, 0x7a | 0x7c | 0xa4);
                c | u32::from(high) << 17
            } else {
                let (row, at) = hkscs_cell(a, column).ok_or(84)?;
                let high = pages::HKSCS_HIGH
                    .get(at / 16)
                    .is_some_and(|w| w >> (at % 16) & 1 != 0);
                let low = pages::HKSCS.get(row).and_then(|r| r.get(column));
                let c = listed(low.map_or(0, |&c| c.into()) | u32::from(high) << 17)?;
                if c >> 8 == 0xdc {
                    let base = if c & 8 == 0 { 0xca } else { 0xea };
                    let accent = if c & 4 == 0 { 0x304 } else { 0x30c };
                    return Ok((Text::Pair(base, accent), 2));
                }
                c
            }
        }
        EUCKR => match grid(a, b, 0xa1, 93, 94) {
            Some((row, column)) => cell(&pages::KSC, Some((ksc_dense(row).ok_or(84)?, column)))?,
            None => unlisted(&pages::KSC, 0xac00, hangul(a, b).ok_or(84)?, false),
        },
        _ => {
            if from == GB2312 && b < 0xa1 {
                return Err(84);
            }
            if let Some(column) = gb_column(b) {
                cell(&pages::GB18030, Some((usize::from(a) - 0x81, column)))?
            } else {
                if from != GB18030 || !b.is_ascii_digit() {
                    return Err(84);
                }
                if avail < 4 {
                    return Err(22);
                }
                let c = match gb_linear(bytes).ok_or(84)? {
                    Linear::Basic(n) => unlisted(&pages::GB18030, 0x80, n, true),
                    Linear::Other(c) => c,
                };
                return char(c, 4);
            }
        }
    };
    char(c, 2)
}
fn decode(bytes: [u8; 4], avail: usize, from: u8) -> Result<(u32, usize), i32> {
    if from == UTF8 {
        return decode_utf8(bytes, avail);
    }
    let a = bytes[0];
    if from == LATIN1 {
        return Ok((a as u32, 1));
    }
    if from == ASCII {
        return if a < 128 { Ok((a as u32, 1)) } else { Err(84) };
    }
    if from >= 32 {
        let c = legacy_page(from).map_or(0, |page| page_char(page, a).into());
        return if c != 0 || a == 0 {
            Ok((c, 1))
        } else {
            Err(84)
        };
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
    decode_16(
        bytes,
        avail,
        matches!(from, U16LE | UCSLE),
        matches!(from, UCSLE | UCSBE),
    )
}

verus! {
#[inline(always)]
fn decode_16(bytes: [u8; 4], avail: usize, little: bool, ucs: bool) -> (r: Result<(u32, usize), i32>)
    ensures match r {
        Ok((c,n)) => scalar_spec(c) && n<=avail && (n==2 || n==4),
        Err(e) => e==22 || e==84,
    },
{
    if avail < 2 {
        return Err(22);
    }
    let hi = word16(bytes[0], bytes[1], little);
    if scalar(hi) {
        return Ok((hi, 2));
    }
    if ucs || hi >= 0xdc00 {
        return Err(84);
    }
    if avail < 4 {
        return Err(22);
    }
    let lo = word16(bytes[2], bytes[3], little);
    if lo < 0xdc00 { return Err(84); }
    if lo > 0xdfff { return Err(84); }
    Ok((pair(hi, lo), 4))
}
}
/// The cell of a character in JIS X 0208.
fn jis_cell(c: u32) -> Option<(usize, usize)> {
    let split = |at: u16| (usize::from(at >> 8), usize::from(at & 255));
    let get = |&at: &u16| {
        let (row, column) = split(at);
        pages::JIS0208
            .get(row)
            .and_then(|r| r.get(column))
            .map_or(0, |&c| c.into())
    };
    let at = pages::JIS_ORDER.partition_point(|at| get(at) < c);
    let found = pages::JIS_ORDER.get(at).filter(|at| get(at) == c)?;
    Some((jis_original((*found >> 8) as u8), usize::from(*found & 255)))
}
const MOST: usize = 8;
fn encode_wide(c: u32, to: u8) -> ([u8; MOST], usize, bool) {
    if c < 128 {
        return ([c as u8, 0, 0, 0, 0, 0, 0, 0], 1, false);
    }
    let half = half_kana(c);
    match to {
        SJIS => match (c, half) {
            (0xa5, _) => return ([b'\\', 0, 0, 0, 0, 0, 0, 0], 1, true),
            (0x203e, _) => return ([b'~', 0, 0, 0, 0, 0, 0, 0], 1, true),
            (_, Some(k)) => return ([k + 0x80, 0, 0, 0, 0, 0, 0, 0], 1, false),
            _ => {}
        },
        EUCJP => {
            if let Some(k) = half {
                return ([0x8e, k + 0x80, 0, 0, 0, 0, 0, 0], 2, false);
            }
        }
        _ => {
            let one = match (c, half) {
                (0xa5, _) => Some((b'J', b'\\')),
                (0x203e, _) => Some((b'J', b'~')),
                (_, Some(k)) => Some((b'I', k)),
                _ => None,
            };
            if let Some((set, k)) = one {
                return ([27, b'(', set, k, 27, b'(', b'B', 0], 7, false);
            }
        }
    }
    let Some((row, column)) = jis_cell(c).filter(|&(row, column)| row < 84 && column < 94) else {
        return ([b'*', 0, 0, 0, 0, 0, 0, 0], 1, true);
    };
    let (row, column) = (row as u8, column as u8);
    match to {
        SJIS => {
            let (a, b) = sjis_bytes(row, column);
            ([a, b, 0, 0, 0, 0, 0, 0], 2, false)
        }
        EUCJP => ([row + 0xa1, column + 0xa1, 0, 0, 0, 0, 0, 0], 2, false),
        _ => (
            [27, b'$', b'B', row + 0x21, column + 0x21, 27, b'(', b'B'],
            8,
            false,
        ),
    }
}
fn encode(c: u32, to: u8) -> ([u8; MOST], usize, bool) {
    if matches!(to, SJIS | EUCJP | ISO2022JP) {
        return encode_wide(c, to);
    }
    let ([a, b, c, d], n, replaced) = encode_short(c, to);
    ([a, b, c, d, 0, 0, 0, 0], n, replaced)
}
fn encode_short(c: u32, to: u8) -> ([u8; 4], usize, bool) {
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
            let c = if matches!(to, UCS | UCSBE | UCSLE) {
                ucs_scalar(c)
            } else {
                c
            };
            let (bytes, n) = encode_16(c, matches!(to, U16LE | UCSLE));
            (bytes, n, false)
        }
        _ => {
            // Not every page has the ASCII characters in their places.
            if let Some(page) = legacy_page(to) {
                if c <= 255 && u32::from(page_char(page, c as u8)) == c {
                    return ([c as u8, 0, 0, 0], 1, false);
                }
                if let Some(pos) = find_byte(page, c) {
                    return ([pos, 0, 0, 0], 1, false);
                }
                return ([find_byte(page, 42).unwrap_or(42), 0, 0, 0], 1, true);
            }
            ([42, 0, 0, 0], 1, true)
        }
    }
}

verus! {
spec fn utf16_word_value(a:u8,b:u8,little:bool)->int {
    if little { b as int*256+a as int } else { a as int*256+b as int }
}
#[inline(always)]
fn bytes16(v:u32,little:bool)->(r:[u8;2])
    requires v<=65535,
    ensures utf16_word_value(r[0],r[1],little)==v,
{
    let hi = (v / 256) as u8;
    let lo = (v % 256) as u8;
    proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod(v as int,256); }
    if little { [lo, hi] } else { [hi, lo] }
}
#[inline(always)]
fn encode_16(c:u32,little:bool)->(r:([u8;4],usize))
    requires scalar_spec(c),
    ensures r.1==if c<=65535 {2usize} else {4usize},
        r.1==2 ==> utf16_word_value(r.0[0],r.0[1],little)==c,
        r.1==4 ==> {
            let hi=utf16_word_value(r.0[0],r.0[1],little);
            let lo=utf16_word_value(r.0[2],r.0[3],little);
            0xd800<=hi<=0xdbff && 0xdc00<=lo<=0xdfff && c as int==0x10000+(hi-0xd800)*1024+lo-0xdc00
        },
{
    if c <= 65535 {
        let [a,b] = bytes16(c,little);
        ([a,b,0,0],2)
    } else {
        let (hi,lo) = split_pair(c);
        let [a,b] = bytes16(hi,little);
        let [e,f] = bytes16(lo,little);
        ([a,b,e,f],4)
    }
}
}

#[unsafe(no_mangle)]
/// # Safety
/// Valid descriptor, exclusive state, initialized outer cursor slots as required by
/// the C restrict-qualified interface, and readable/writable data buffers.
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
    if let Some(mode) = direct_source(cd.addr())
        && !output.is_null()
        && !ol.is_null()
    {
        // Choose the lookup before entering the per-byte loop.
        return unsafe {
            match legacy_page(mode) {
                Some(Page::Upper(upper)) => direct_utf8(input, il, output, ol, |a| {
                    single_byte(a, mode, Some(Page::Upper(upper)))
                }),
                Some(Page::Full(full)) => direct_utf8(input, il, output, ol, |a| {
                    single_byte(a, mode, Some(Page::Full(full)))
                }),
                None => direct_utf8(input, il, output, ol, |a| single_byte(a, mode, None)),
            }
        };
    }
    if cd.addr() & 1 != 0 && !output.is_null() && !ol.is_null() {
        let from = (cd.addr() >> 8) as u8;
        let to = ((cd.addr() >> 1) & 127) as u8;
        if from == UTF8 && matches!(to, U16LE | U16BE | U16) {
            return unsafe { unicode::<true>(input, il, output, ol, to == U16LE) };
        }
        if to == UTF8 && matches!(from, U16LE | U16BE) {
            return unsafe { unicode::<false>(input, il, output, ol, from == U16LE) };
        }
    }
    unsafe { convert(cd, input, il, output, ol) }
}

/// # Safety
/// The same active buffers and cursor slots as `iconv`, with non-empty
/// input and non-null output slots. The decoder supplies only scalars.
#[inline(always)]
unsafe fn direct_utf8(
    input: *mut *mut c_char,
    il: *mut usize,
    output: *mut *mut c_char,
    ol: *mut usize,
    decode: impl Fn(u8) -> Option<u16>,
) -> usize {
    let mut p = unsafe { input.read() }.cast::<u8>();
    let mut dst = unsafe { output.read() }.cast::<u8>();
    let mut left = unsafe { il.read() };
    let mut room = unsafe { ol.read() };
    let original = left;
    let error = loop {
        // Read only the byte being committed, including for overlapping buffers.
        let Some(c) = decode(unsafe { p.read() }) else {
            break 84;
        };
        let Some((b, n, rest, space)) = direct(c, left, room) else {
            break 7;
        };
        if dst.is_null() {
            break 7;
        }
        // The complete character fits. Never write a partial sequence on E2BIG.
        unsafe {
            match n {
                1 => dst.write(b[0]),
                2 => dst.cast::<[u8; 2]>().write([b[0], b[1]]),
                _ => dst.cast::<[u8; 3]>().write([b[0], b[1], b[2]]),
            }
            p = p.add(1);
            dst = dst.add(n);
        }
        left = rest;
        room = space;
        if left == 0 {
            break 0;
        }
    };
    if left != original {
        unsafe {
            input.write(p.cast());
            il.write(left);
            output.write(dst.cast());
            ol.write(room);
        }
    }
    if error == 0 { 0 } else { errs(error) }
}

/// # Safety
/// The same active buffers and cursor slots as `iconv`; both output slots
/// are non-null. The input is non-empty on entry.
#[inline(never)]
unsafe fn unicode<const TO_UTF16: bool>(
    input: *mut *mut c_char,
    il: *mut usize,
    output: *mut *mut c_char,
    ol: *mut usize,
    little: bool,
) -> usize {
    let mut p = unsafe { input.read() }.cast::<u8>();
    let mut dst = unsafe { output.read() }.cast::<u8>();
    let mut left = unsafe { il.read() };
    let mut room = unsafe { ol.read() };
    let original = left;
    let error = loop {
        if TO_UTF16 && unsafe { p.read() } < 128 {
            if room < 2 || dst.is_null() {
                break 7;
            }
            let limit = left.min(room / 2);
            let mut n = 0;
            while n < limit {
                // The whole output unit fits; read the source before storing it.
                let byte = unsafe { p.add(n).read() };
                if byte >= 128 {
                    break;
                }
                let word = if little { [byte, 0] } else { [0, byte] };
                unsafe { dst.add(2 * n).cast::<[u8; 2]>().write_unaligned(word) };
                n += 1;
            }
            unsafe {
                p = p.add(n);
                dst = dst.add(2 * n);
            }
            left -= n;
            room -= 2 * n;
            if left == 0 {
                break 0;
            }
        }
        let avail = left.min(4);
        // The source length is explicit. Copy only bytes in that range and
        // load them before writing, including when the data buffers overlap.
        let bytes = unsafe {
            match avail {
                1 => [p.read(), 0, 0, 0],
                2 => [p.read(), p.add(1).read(), 0, 0],
                3 => [p.read(), p.add(1).read(), p.add(2).read(), 0],
                _ => p.cast::<[u8; 4]>().read_unaligned(),
            }
        };
        let (c, used) = match if TO_UTF16 {
            decode_utf8(bytes, avail)
        } else {
            decode_16(bytes, avail, little, false)
        } {
            Ok(item) => item,
            Err(e) => break e,
        };
        let (b, n) = if TO_UTF16 {
            encode_16(c, little)
        } else {
            encode_u8(c)
        };
        let Some((next_left, next_room)) = budget(left, used, room, n) else {
            break 7;
        };
        if dst.is_null() {
            break 7;
        }
        // Decode first to retain error precedence; commit only a whole scalar.
        unsafe {
            match n {
                1 => dst.write(b[0]),
                2 => dst.cast::<[u8; 2]>().write_unaligned([b[0], b[1]]),
                3 => dst.cast::<[u8; 3]>().write_unaligned([b[0], b[1], b[2]]),
                _ => dst.cast::<[u8; 4]>().write_unaligned(b),
            }
            p = p.add(used);
            dst = dst.add(n);
        }
        left = next_left;
        room = next_room;
        if left == 0 {
            break 0;
        }
    };
    if left != original {
        unsafe {
            input.write(p.cast());
            il.write(left);
            output.write(dst.cast());
            ol.write(room);
        }
    }
    if error == 0 { 0 } else { errs(error) }
}

/// # Safety
/// Call only after `iconv`'s guard: `input` and `il` are non-null pointers to
/// live, initialized slots, `*input` is non-null, and `*il > 0` on entry.
/// The buffers and slots satisfy `iconv`'s contract, including its overlap rule.
/// `cd` is the same descriptor, with exclusive access to any state it owns.
#[inline(never)]
unsafe fn convert(
    cd: *mut c_void,
    input: *mut *mut c_char,
    il: *mut usize,
    output: *mut *mut c_char,
    ol: *mut usize,
) -> usize {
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
        let decoded = if (SJIS..=EUCKR).contains(&from) {
            let set = if state.is_null() {
                0
            } else {
                unsafe { (*state).fixed }
            };
            decode_wide(bytes, avail, from, set)
        } else {
            decode(bytes, avail, from).map(|(c, n)| (Text::Char(c), n))
        };
        let (text, used) = match decoded {
            Ok(pair) => pair,
            Err(e) => return errs(e),
        };
        let mut encoded = [0; 2 * MOST];
        let mut written = 0;
        let mut replaced = false;
        let mut add = |c| {
            let (bytes, n, other) = encode(c, to);
            for (to, from) in encoded.iter_mut().skip(written).zip(bytes) {
                *to = from;
            }
            written += n;
            replaced |= other;
        };
        match text {
            Text::Char(c) => add(c),
            Text::Pair(a, b) => {
                add(a);
                add(b);
            }
            Text::Shift(set) => {
                let Some((left, _)) = budget(remaining, used, 0, 0) else {
                    return errs(22);
                };
                unsafe {
                    (*state).fixed = set;
                    input.write(p.add(used));
                    il.write(left);
                }
                continue;
            }
        }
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
