//! Native C/C.UTF-8 byte and wide-character conversion.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::manual_range_contains)]
use core::ptr::null;
use vstd::prelude::*;
const ERR: usize = usize::MAX;
const MORE: usize = usize::MAX - 1;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
#[repr(C)]
pub struct State {
    word: u32,
    reserved: u32,
}
const _: () = assert!(core::mem::size_of::<State>() == 8);
#[inline(always)]
fn implicit(offset: usize) -> *mut State {
    let tp: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("mov {}, fs:[0]",out(reg)tp,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tp = crate::arch::thread_record();
        }
        tp.add(offset).cast()
    }
}
verus! {
#[derive(Clone,Copy)]
struct Pending{v:u32,left:u8,class:u8}
#[inline(always)]
fn start(c:u8)->(r:Pending)
    ensures r.left<=3,r.v<=31,r.class<=4,
        (r.left!=0)==(194<=c<=244),
        r.left==if 194<=c<=223 {1u8} else if 224<=c<=239 {2u8} else if 240<=c<=244 {3u8}else{0u8},
        r.v==if 194<=c<=223 {(c-192) as u32}else if 224<=c<=239 {(c-224) as u32}
             else if 240<=c<=244 {(c-240) as u32}else{0u32},
        r.class==if c==224 {1u8}else if c==237 {2u8}else if c==240 {3u8}else if c==244 {4u8}else{0u8}
{
    let (v,left)=if c>=194&&c<=223{((c-192) as u32,1)}
        else if c>=224&&c<=239{((c-224) as u32,2)}
        else if c>=240&&c<=244{((c-240) as u32,3)}
        else{(0,0)};
    let class=match c{224=>1,237=>2,240=>3,244=>4,_=>0};
    Pending{v,left,class}
}
#[inline(always)]
fn continuation(c:u8,class:u8)->(r:bool)
    ensures r==(128<=c<=191 && (class!=1 || c>=160) && (class!=2 || c<=159)
              && (class!=3 || c>=144) && (class!=4 || c<=143))
{c>=128&&c<=191 && (class!=1||c>=160)&&(class!=2||c<=159)&&(class!=3||c>=144)&&(class!=4||c<=143)}
#[inline(always)]
fn push(v:u32,c:u8)->(r:u32)
    requires v<=0x1f_ffff,128<=c<=191
    ensures r==64*v as int+c-128,r<=0x7ff_ffff
{v*64+(c-128) as u32}
#[inline(always)]
fn scalar(c:u32)->(r:bool)
    ensures r==(c<=0x10ffff && !(0xd800<=c<=0xdfff))
{c<=0x10ffff && (c<0xd800||c>0xdfff)}
#[inline(always)]
fn utf_width(c:u32)->(r:usize)
    ensures r==if c<=0x7f{1usize}else if c<=0x7ff{2usize}
               else if c<=0xffff&&!(0xd800<=c<=0xdfff){3usize}
               else if 0x10000<=c<=0x10ffff{4usize}else{0usize}
{
    if c<128{1}else if c<2048{2}else if !scalar(c){0}else if c<=0xffff{3}else{4}
}
#[inline(always)]
fn unit(c:u8)->(r:u32)
    ensures r==if c<128 {c as int}else {0xdf00int+c as int}
{if c<128{c as u32}else{0xdf00+c as u32}}
#[inline(always)]
fn ascii_back(c:u32)->(r:Option<u8>)
    ensures if c<128 {r==Some(c as u8)}else if 0xdf80<=c<=0xdfff {r==Some((c-0xdf00) as u8)}else{r==None}
{if c<128{Some(c as u8)}else if c>=0xdf80&&c<=0xdfff{Some((c-0xdf00) as u8)}else{None}}
#[inline(always)]
fn feed(p:Pending,c:u8)->(r:Option<Pending>)
    requires p.v<=0x1f_ffff,0<p.left<=3
    ensures match r {
        None => !(128<=c<=191 && (p.class!=1 || c>=160) && (p.class!=2 || c<=159)
              && (p.class!=3 || c>=144) && (p.class!=4 || c<=143)),
        Some(q) => 128<=c<=191 && (p.class!=1 || c>=160) && (p.class!=2 || c<=159)
              && (p.class!=3 || c>=144) && (p.class!=4 || c<=143)
              && q.v==64*p.v as int+c-128 && q.class==0 && q.left+1==p.left
    }
{
    if !continuation(c,p.class){None}
    else{Some(Pending{v:push(p.v,c),left:p.left-1,class:0})}
}
#[inline(always)]
fn utf_bytes(c:u32)->(r:([u8;4],usize))
    ensures r.1<=4, (r.1==0)==(c>0x10ffff || 0xd800<=c<=0xdfff),
    r.1==1 ==> r.0@[0]==c && c<128,
    r.1==2 ==> r.0@[0]==192+c/64 && r.0@[1]==128+c%64,
    r.1==3 ==> r.0@[0]==224+c/4096 && r.0@[1]==128+(c/64)%64 && r.0@[2]==128+c%64,
    r.1==4 ==> r.0@[0]==240+c/262144 && r.0@[1]==128+(c/4096)%64 &&
        r.0@[2]==128+(c/64)%64 && r.0@[3]==128+c%64,
    forall |j:int| 1<=j<r.1 ==> 128<=#[trigger] r.0@[j]<=191
{
    let n=utf_width(c);
    let a=(128+c%64) as u8;
    let b=(128+(c/64)%64) as u8;
    let d=(128+(c/4096)%64) as u8;
    let out=match n{
        1=>[c as u8,0,0,0],
        2=>[(192+c/64) as u8,a,0,0],
        3=>[(224+c/4096) as u8,b,a,0],
        4=>[(240+c/262144) as u8,d,b,a],
        _=>[0;4],
    };
    (out,n)
}

/// The character of two bytes, as start() and feed() give it.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn two(a:u8,b:u8)->(r:Option<u32>)
    requires 194<=a<=223
    ensures r==if 128<=b<=191 {Some((64*(a-192)+(b-128)) as u32)} else {None::<u32>}
{if b>=128&&b<=191 {Some((a-192) as u32*64+(b-128) as u32)} else {None}}
/// The character of three bytes, as start() and feed() give it: neither too
/// long an encoding nor a surrogate.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn three(a:u8,b:u8,c:u8)->(r:Option<u32>)
    requires 224<=a<=239
    ensures r==if 128<=b<=191 && 128<=c<=191 && (a!=224 || b>=160) && (a!=237 || b<=159)
        {Some((4096*(a-224)+64*(b-128)+(c-128)) as u32)} else {None::<u32>}
{
    if b<128||b>191||c<128||c>191 {return None;}
    let v=(a-224) as u32*4096+(b-128) as u32*64+(c-128) as u32;
    if v>=0x800&&(v<0xd800||v>0xdfff) {Some(v)} else {None}
}

#[inline(always)]
fn tag(c:u8)->(b:u32)
    ensures b==match c {1=>0xb0000000u32,2=>0xd0000000u32,3=>0xb8000000u32,4=>0xd8000000u32,_=>0xc0000000u32},
{match c {1=>0xb0000000,2=>0xd0000000,3=>0xb8000000,4=>0xd8000000,_=>0xc0000000}}
#[inline(always)]
fn length_tag(left:u8)->(b:u32)
    ensures b==if left==3 {0x030c0000u32} else if left==2 {0x03000000u32} else {0u32},
{if left==3 {0x030c0000} else if left==2 {0x03000000} else {0}}
#[inline(always)]
fn unpack(w:u32)->(r:Pending)
    ensures r.v==w&0x7fffu32, r.v<=32767, r.left<=3,r.class<=4,
       r.left==if w<0x80000000 {0u8} else if w&0x000c0000u32!=0 {3u8}
             else if w&0x03000000u32!=0 {2u8} else {1u8},
       r.class==match w&0xf8000000u32 {
             0xb0000000=>1u8,0xd0000000=>2u8,0xb8000000=>3u8,0xd8000000=>4u8,_=>0u8},
{
    assert(w&0x7fffu32<=32767) by(bit_vector);
    Pending{v:w&0x7fff,left:if w<0x80000000{0}else if w&0xc0000!=0{3}
       else if w&0x3000000!=0{2}else{1},class:match w&0xf8000000{
       0xb0000000=>1,0xd0000000=>2,0xb8000000=>3,0xd8000000=>4,_=>0}}
}
#[inline(always)]
fn pack(p:Pending)->(r:u32)
    requires p.v<=32767,1<=p.left<=3,p.class<=4,
    ensures r>=0x80000000,r&0x7fffu32==p.v, r&0xf8000000u32==
        match p.class {1=>0xb0000000u32,2=>0xd0000000u32,3=>0xb8000000u32,4=>0xd8000000u32,_=>0xc0000000u32},
        r&0x030c0000u32==if p.left==3 {0x030c0000u32} else if p.left==2 {0x03000000u32} else {0u32},
{
 let c=tag(p.class);let n=length_tag(p.left);let v=p.v;
 let w=c|n|v;
 assert(w>=0x80000000 && w&0x7fffu32==v && w&0xf8000000u32==c && w&0x030c0000u32==n) by(bit_vector)
 requires v<=32767u32, w==c|n|v, c==0xb0000000u32||c==0xd0000000u32||c==0xb8000000u32||c==0xd8000000u32||c==0xc0000000u32,
       n==0x030c0000u32||n==0x03000000u32||n==0u32;
 w
}

}
#[inline(always)]
fn mode() -> bool {
    __ctype_get_mb_cur_max() > 1
}
#[inline(always)]
fn err() -> usize {
    unsafe {
        __errno_location().write(84);
    }
    ERR
}
unsafe fn decode(dst: *mut i32, src: *const u8, n: usize, word: &mut u32, utf: bool) -> usize {
    if src.is_null() {
        if *word != 0 {
            *word = 0;
            return err();
        }
        return 0;
    }
    if n == 0 {
        return MORE;
    }
    let mut i = 0;
    let mut p = unpack(*word);
    if p.left == 0 {
        let c = unsafe { src.read() };
        if c < 128 || !utf {
            if !dst.is_null() {
                unsafe {
                    dst.write(unit(c) as i32);
                }
            }
            return usize::from(c != 0);
        }
        p = start(c);
        if p.left == 0 {
            *word = 0;
            return err();
        }
        i = 1;
    }
    while i < n && p.left != 0 {
        let c = unsafe { src.add(i).read() };
        match feed(p, c) {
            Some(q) => p = q,
            None => {
                *word = 0;
                return err();
            }
        }
        i += 1;
    }
    if p.left != 0 {
        if p.v > 32767 || p.left > 3 || p.class > 4 {
            *word = 0;
            return err();
        }
        *word = pack(p);
        return MORE;
    }
    *word = 0;
    if !dst.is_null() {
        unsafe {
            dst.write(p.v as i32);
        }
    }
    i
}
/// Convert complete characters from the initial state on. Return the bytes read
/// and the characters written, or only counted if the destination is null.
/// The run ends before a zero byte, before anything that is not a complete and
/// valid character within the bytes, and when room is used up; the caller
/// passes that position to decode, which alone sets errors and states.
///
/// # Safety
/// As decode for the bytes up to a zero byte or the bound; dst is null or has
/// room for the given number of characters.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn run(
    dst: *mut i32,
    src: *const u8,
    bytes: usize,
    room: usize,
    utf: bool,
) -> (usize, usize) {
    let (mut used, mut made) = (0, 0);
    let put = |at: usize, c: u32| {
        if !dst.is_null() {
            // SAFETY: at is below room.
            unsafe { dst.add(at).write(c as i32) }
        }
    };
    while used < bytes && made < room {
        // SAFETY: no byte before this one is zero.
        let p = unsafe { src.add(used) };
        // SAFETY: as above.
        let c = unsafe { p.read() };
        if c == 0 {
            break;
        }
        if c < 128 || !utf {
            let mut plain = 1;
            if bytes - used >= 16 && room - made >= 16 && p as usize % 4096 <= 4080 {
                // SAFETY: the group starts at a readable byte and stays in its
                // page. All of it is part of the string before it is written.
                unsafe {
                    plain = if utf {
                        wide16::ascii(p)
                    } else {
                        wide16::text(p)
                    };
                    if plain == 16 {
                        if !dst.is_null() {
                            wide16::widen(dst.add(made), p);
                        }
                        used += 16;
                        made += 16;
                        continue;
                    }
                }
            }
            if plain >= 4 {
                if !dst.is_null() {
                    // SAFETY: both extents hold this many characters.
                    unsafe { wide16::widen_part(dst.add(made), p, plain) }
                }
                used += plain;
                made += plain;
                continue;
            }
            for i in 0..plain {
                // SAFETY: the leading bytes of the group are not zero.
                put(made + i, unit(unsafe { p.add(i).read_volatile() }));
            }
            used += plain;
            made += plain;
            continue;
        }
        if bytes - used >= 3 && c >= 194 && c < 240 {
            // SAFETY: a byte is only read if the one before it is not zero.
            unsafe {
                let b = p.add(1).read();
                if c < 224 {
                    let Some(v) = two(c, b) else { break };
                    put(made, v);
                    used += 2;
                } else {
                    if b < 128 {
                        break;
                    }
                    let Some(v) = three(c, b, p.add(2).read()) else {
                        break;
                    };
                    put(made, v);
                    used += 3;
                }
            }
            made += 1;
            continue;
        }
        let mut q = start(c);
        if q.left == 0 || bytes - used <= usize::from(q.left) {
            break;
        }
        let mut at = 1;
        while q.left != 0 {
            // SAFETY: each earlier byte was accepted, so it was not zero.
            match feed(q, unsafe { p.add(at).read() }) {
                Some(next) => q = next,
                None => return (used, made),
            }
            at += 1;
        }
        put(made, q.v);
        used += at;
        made += 1;
    }
    (used, made)
}
fn encode(c: u32, utf: bool) -> ([u8; 4], usize) {
    if !utf {
        return match ascii_back(c) {
            Some(b) => ([b, 0, 0, 0], 1),
            None => ([0; 4], 0),
        };
    }
    utf_bytes(c)
}
unsafe fn emit(dst: *mut u8, out: [u8; 4], n: usize) {
    if n > 0 {
        unsafe {
            dst.write(out[0]);
        }
    }
    if n > 1 {
        unsafe {
            dst.add(1).write(out[1]);
        }
    }
    if n > 2 {
        unsafe {
            dst.add(2).write(out[2]);
        }
    }
    if n > 3 {
        unsafe {
            dst.add(3).write(out[3]);
        }
    }
}
/// # Safety
/// C mbrtowc pointers, initialized conversion state, and serialization of implicit state.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbrtowc(d: *mut i32, s: *const u8, n: usize, st: *mut State) -> usize {
    let state = if st.is_null() { implicit(200) } else { st };
    unsafe { decode(d, s, n, &mut (*state).word, mode()) }
}
/// # Safety
/// See mbrtowc.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbrlen(s: *const u8, n: usize, st: *mut State) -> usize {
    let state = if st.is_null() { implicit(208) } else { st };
    unsafe { mbrtowc(core::ptr::null_mut(), s, n, state) }
}
/// # Safety
/// A non-null pointer refers to initialized mbstate_t storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbsinit(st: *const State) -> i32 {
    let w = if st.is_null() {
        None
    } else {
        Some(unsafe { (*st).word })
    };
    initial(w)
}
/// # Safety
/// Valid C mbtowc arguments.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbtowc(d: *mut i32, s: *const u8, n: usize) -> i32 {
    if s.is_null() {
        return 0;
    }
    let r = unsafe { decode(d, s, n, &mut 0, mode()) };
    if r == MORE {
        return err() as i32;
    }
    r as i32
}
/// # Safety
/// Valid C mblen arguments.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mblen(s: *const u8, n: usize) -> i32 {
    unsafe { mbtowc(core::ptr::null_mut(), s, n) }
}
/// # Safety
/// Non-null destination has capacity for the selected locale's maximum character length.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcrtomb(d: *mut u8, c: i32, _st: *mut State) -> usize {
    if d.is_null() {
        return 1;
    }
    let (out, n) = encode(c as u32, mode());
    if n == 0 {
        return err();
    }
    unsafe {
        emit(d, out, n);
    }
    n
}
/// # Safety
/// See wcrtomb.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wctomb(d: *mut u8, c: i32) -> i32 {
    if d.is_null() {
        return 0;
    }
    unsafe { wcrtomb(d, c, core::ptr::null_mut()) as i32 }
}
/// # Safety
/// Input is valid C wide string, source pointer and output have C restrict extents.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsrtombs(
    d: *mut u8,
    src: *mut *const i32,
    n: usize,
    _st: *mut State,
) -> usize {
    let mut p = unsafe { src.read() };
    let counting = d.is_null();
    let utf = mode();
    let mut i = 0;
    while counting || i < n {
        let c = unsafe { p.read() };
        if c == 0 {
            if !counting {
                unsafe {
                    d.add(i).write(0);
                    src.write(null());
                }
            }
            return i;
        }
        let (out, k) = encode(c as u32, utf);
        if k == 0 {
            return err();
        }
        if !counting {
            if k > n - i {
                return i;
            }
            unsafe {
                emit(d.add(i), out, k);
            }
        }
        i += k;
        p = unsafe { p.add(1) };
        if !counting {
            unsafe {
                src.write(p);
            }
        }
    }
    i
}
/// # Safety
/// Input is valid C wide string, output storage has C restrict extent.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcstombs(d: *mut u8, src: *const i32, n: usize) -> usize {
    let mut p = src;
    unsafe { wcsrtombs(d, &mut p, n, core::ptr::null_mut()) }
}
/// # Safety
/// Input is valid C byte string, pointers and state follow C caller requirements.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbsrtowcs(
    d: *mut i32,
    src: *mut *const u8,
    n: usize,
    st: *mut State,
) -> usize {
    let mut p = unsafe { src.read() };
    let counting = d.is_null();
    let utf = mode();
    let mut state = if st.is_null() {
        0
    } else {
        unsafe { (*st).word }
    };
    let mut i = 0;
    while counting || i < n {
        #[cfg(target_arch = "aarch64")]
        if state == 0 {
            // SAFETY: the C contract gives the string and room for n characters.
            let (used, made) = unsafe {
                if counting {
                    run(d, p, usize::MAX, usize::MAX, utf)
                } else {
                    run(d.add(i), p, usize::MAX, n - i, utf)
                }
            };
            // SAFETY: the bytes used are part of the string.
            p = unsafe { p.add(used) };
            i += made;
            if !counting && i == n {
                break;
            }
            // SAFETY: the run stopped inside the string. The state is initial.
            if unsafe { p.read() } == 0 {
                if !counting {
                    // SAFETY: i < n, so there is room for the terminator.
                    unsafe {
                        d.add(i).write(0);
                        src.write(null());
                    }
                }
                return i;
            }
        }
        let mut c = 0;
        // decode stops on the first invalid (including embedded terminator
        // during a pending sequence); no read can cross the terminating NUL.
        let k = unsafe { decode(&mut c, p, 4, &mut state, utf) };
        if k == ERR || k == MORE {
            if !counting {
                unsafe {
                    src.write(p);
                    if !st.is_null() {
                        (*st).word = 0;
                    }
                }
            }
            return if k == MORE { err() } else { k };
        }
        if !counting && !st.is_null() {
            unsafe {
                (*st).word = state;
            }
        }
        if k == 0 {
            if !counting {
                unsafe {
                    d.add(i).write(0);
                    src.write(null());
                }
            }
            return i;
        }
        if !counting {
            unsafe {
                d.add(i).write(c);
            }
        }
        i += 1;
        p = unsafe { p.add(k) };
    }
    if !counting {
        unsafe {
            src.write(p);
        }
    }
    i
}
/// # Safety
/// Valid C input and destination for mbstowcs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbstowcs(d: *mut i32, src: *const u8, n: usize) -> usize {
    let mut p = src;
    unsafe { mbsrtowcs(d, &mut p, n, core::ptr::null_mut()) }
}

use core::ffi::{CStr, c_char};
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __ctype_get_mb_cur_max() -> usize {
    mode_width(locale_ext::effective_utf())
}
/// Every category name and a separator each; the last one becomes the NUL.
static mut JOINED: [u8; locale_map::JOINED] = [0; locale_map::JOINED];

/// # Safety
/// Name is null or a readable C string, with the usual C environment
/// ownership. The result stays valid until the next call for all categories.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn setlocale(category: i32, name: *const c_char) -> *mut c_char {
    if !category_valid(category) {
        return core::ptr::null_mut();
    }
    let lock = locale_map::Guard::take();
    let name = (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) }.to_bytes());
    if category != 6 {
        let category = category as usize;
        if let Some(name) = name {
            locale_ext::set_global(category, locale_map::find(category, name, &lock));
        }
        return locale_map::label(locale_ext::global_map(category)).cast_mut();
    }
    if let Some(mut rest) = name {
        // Parts name the categories in order and the last one repeats. An
        // overlong part is skipped in favour of the preceding name.
        let mut part = locale_map::field(b"C.UTF-8");
        let mut chosen = [null(); locale_map::CATEGORIES];
        for (category, map) in chosen.iter_mut().enumerate() {
            let end = locale_map::part_length(rest, b';');
            if let Some(text) = rest.get(..end)
                && end <= 23
            {
                part = locale_map::field(text);
                if let Some(tail) = rest.get(end + 1..) {
                    rest = tail;
                }
            }
            let end = locale_map::part_length(&part, 0);
            *map = locale_map::find(category, part.get(..end).unwrap_or_default(), &lock);
        }
        for (category, map) in chosen.into_iter().enumerate() {
            locale_ext::set_global(category, map);
        }
    }
    let first = locale_ext::global_map(0);
    if (1..locale_map::CATEGORIES).all(|i| core::ptr::eq(locale_ext::global_map(i), first)) {
        return locale_map::label(first).cast_mut();
    }
    let out = (&raw mut JOINED).cast::<u8>();
    let mut at = 0;
    for i in 0..locale_map::CATEGORIES {
        // SAFETY: names have at most 23 bytes, so joined_next bounds every
        // write; the lock excludes other writers.
        unsafe {
            let text = CStr::from_ptr(locale_map::label(locale_ext::global_map(i))).to_bytes();
            core::ptr::copy_nonoverlapping(text.as_ptr(), out.add(at), text.len());
            at = locale_map::joined_next(i, at, text.len());
            out.add(at - 1).write(if i == 5 { 0 } else { b';' });
        }
    }
    out.cast()
}
/// # Safety
/// Source pointer, conversion state, destination and extents follow C
/// mbsnrtowcs; implicit states use per-thread storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbsnrtowcs(
    d: *mut i32,
    src: *mut *const u8,
    mut bytes: usize,
    wide: usize,
    st: *mut State,
) -> usize {
    let mut p = unsafe { src.read() };
    let state = if st.is_null() { implicit(296) } else { st };
    let utf = mode();
    let counting = d.is_null();
    let mut i = 0;
    while !p.is_null() && bytes != 0 && (counting || i < wide) {
        #[cfg(target_arch = "aarch64")]
        if unsafe { (*state).word } == 0 {
            // SAFETY: the C contract gives the bytes and room for wide characters.
            let (used, made) = unsafe {
                if counting {
                    run(d, p, bytes, usize::MAX, utf)
                } else {
                    run(d.add(i), p, bytes, wide - i, utf)
                }
            };
            // SAFETY: the bytes used are part of the string.
            p = unsafe { p.add(used) };
            bytes -= used;
            i += made;
            if bytes == 0 || !counting && i == wide {
                break;
            }
        }
        let mut c = 0;
        let r = unsafe { decode(&mut c, p, bytes, &mut (*state).word, utf) };
        match r {
            ERR => {
                if !counting {
                    unsafe {
                        src.write(p);
                    }
                }
                return ERR;
            }
            MORE => {
                p = unsafe { p.add(bytes) };
                break;
            }
            0 => {
                if !counting {
                    unsafe {
                        d.add(i).write(0);
                    }
                }
                p = null();
                break;
            }
            n => {
                if !counting {
                    unsafe {
                        d.add(i).write(c);
                    }
                }
                i += 1;
                p = unsafe { p.add(n) };
                bytes -= n;
            }
        }
    }
    if !counting {
        unsafe {
            src.write(p);
        }
    }
    i
}
/// # Safety
/// Source pointer, conversion state, destination and extents follow C wcsnrtombs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsnrtombs(
    d: *mut u8,
    src: *mut *const i32,
    mut wide: usize,
    bytes: usize,
    _st: *mut State,
) -> usize {
    let mut p = unsafe { src.read() };
    let utf = mode();
    let counting = d.is_null();
    let mut i = 0;
    while !p.is_null() && wide != 0 {
        let c = unsafe { p.read() };
        let (out, n) = encode(c as u32, utf);
        if n == 0 {
            if !counting {
                unsafe {
                    src.write(p);
                }
            }
            return err();
        }
        if !counting {
            if n > bytes - i {
                break;
            }
            unsafe {
                emit(d.add(i), out, n);
            }
        }
        if c == 0 {
            p = null();
            break;
        }
        i += n;
        p = unsafe { p.add(1) };
        wide -= 1;
    }
    if !counting {
        unsafe {
            src.write(p);
        }
    }
    i
}

verus! {
#[inline(always)]
fn initial(word:Option<u32>)->(r:i32)
    ensures (r==1) == (word.is_none() || word==Some(0)), r==0 || r==1
{ match word {None | Some(0)=>1,_=>0} }

#[inline(always)]
fn mode_width(utf:bool)->(r:usize)
    ensures r==if utf{4usize}else{1usize}
{ if utf {4} else {1} }

#[inline(always)]
fn category_valid(category:i32)->(r:bool)
    ensures r == (0<=category<=6)
{ category>=0 && category<=6 }

}

#[path = "locale_ext.rs"]
mod locale_ext;
#[path = "locale_map.rs"]
mod locale_map;
#[cfg(target_arch = "aarch64")]
#[path = "wide16_aarch64.rs"]
mod wide16;

// Private FILE adapter: stream-bound encoding is captured once, not derived
// from the current thread locale on every subsequent call.
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_stream_mb_decode, __velc_stream_mb_encode");
/// # Safety
/// Valid C pointers for n readable bytes, one wchar_t, initialized packed state.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_stream_mb_decode(
    dst: *mut i32,
    src: *const u8,
    n: usize,
    state: *mut u32,
    utf: bool,
) -> usize {
    unsafe { decode(dst, src, n, &mut *state, utf) }
}
/// # Safety
/// dst has at least four initialized writable byte slots.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_stream_mb_encode(dst: *mut u8, wc: i32, utf: bool) -> usize {
    let (bytes, n) = encode(wc as u32, utf);
    if n == 0 {
        return err();
    }
    unsafe {
        emit(dst, bytes, n);
    }
    n
}

#[path = "uchar.rs"]
mod uchar;

#[cfg(kani)]
#[path = "../../../verification/bounded/mb.rs"]
mod bounded;
