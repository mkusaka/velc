//! Native C/C.UTF-8 byte and wide-character conversion.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::manual_range_contains)]
use super::caller::{Room, Span, Text, extent};
use super::errno::set_errno;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
#[repr(C)]
pub struct State {
    word: u32,
    reserved: u32,
}
const _: () = assert!(core::mem::size_of::<State>() == 8);
/// `f` with the state of the caller, or with the one of the function, which all threads share.
///
/// # Safety
/// `st` is null or a live state that nobody else uses during the call.
#[inline(always)]
unsafe fn with_state<R>(st: *mut State, own: &AtomicU32, f: impl FnOnce(&mut u32) -> R) -> R {
    // SAFETY: the contract.
    if let Some(st) = unsafe { st.as_mut() } {
        return f(&mut st.word);
    }
    let mut w = own.load(Ordering::Relaxed);
    let r = f(&mut w);
    own.store(w, Ordering::Relaxed);
    r
}
verus! {
const ERR:usize=usize::MAX;
const MORE:usize=usize::MAX-1;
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
    if c<194 || c>244 { Pending{v:0,left:0,class:0} }
    else if c<224 { Pending{v:(c-192) as u32,left:1,class:0} }
    else if c<240 { Pending{v:(c-224) as u32,left:2,class:if c==224 {1}else if c==237 {2}else{0}} }
    else { Pending{v:(c-240) as u32,left:3,class:if c==240 {3}else if c==244 {4}else{0}} }
}
#[inline(always)]
fn continuation(c:u8,class:u8)->(r:bool)
    ensures r==(128<=c<=191 && (class!=1 || c>=160) && (class!=2 || c<=159)
              && (class!=3 || c>=144) && (class!=4 || c<=143))
{c>=128&&c<=191 && (class!=1||c>=160)&&(class!=2||c<=159)&&(class!=3||c>=144)&&(class!=4||c<=143)}
#[inline(always)]
fn push(v:u32,c:u8)->(r:u32)
    requires 128<=c<=191
    ensures v<=0x1f_ffff ==> r==64*v as int+c-128
{v.wrapping_mul(64).wrapping_add((c-128) as u32)}
#[inline(always)]
fn scalar(c:u32)->(r:bool)
    ensures r==(c<=0x10ffff && !(0xd800<=c<=0xdfff))
{c<=0x10ffff && (c<0xd800||c>0xdfff)}
spec fn encoded_width(c:u32,utf:bool)->usize {
    if c<=0x7f {1}
    else if !utf {if 0xdf80<=c<=0xdfff {1} else {0}}
    else if c<=0x7ff {2}
    else if c<=0xffff&&!(0xd800<=c<=0xdfff) {3}
    else if 0x10000<=c<=0x10ffff {4}
    else {0}
}
#[inline(always)]
fn utf_width(c:u32)->(r:usize)
    ensures r==encoded_width(c,true),
{
    if c<128{1}else if c<2048{2}else if !scalar(c){0}else if c<=0xffff{3}else{4}
}
/// The character of a byte in the C locale.
pub(super) open spec fn unit_of(c:u8)->i32 {if c<128 {c as i32} else {(0xdf00+c) as i32}}
#[inline(always)]
fn unit(c:u8)->(r:u32)
    ensures r==if c<128 {c as int}else {0xdf00int+c as int},r as i32==unit_of(c),
{if c<128{c as u32}else{0xdf00+c as u32}}
#[inline(always)]
fn ascii_back(c:u32)->(r:Option<u8>)
    ensures if c<128 {r==Some(c as u8)}else if 0xdf80<=c<=0xdfff {r==Some((c-0xdf00) as u8)}else{r==None}
{if c<128{Some(c as u8)}else if c>=0xdf80&&c<=0xdfff{Some((c-0xdf00) as u8)}else{None}}
#[inline(always)]
fn feed(p:Pending,c:u8)->(r:Option<Pending>)
    requires 0<p.left<=3
    ensures match r {
        None => !(128<=c<=191 && (p.class!=1 || c>=160) && (p.class!=2 || c<=159)
              && (p.class!=3 || c>=144) && (p.class!=4 || c<=143)),
        Some(q) => 128<=c<=191 && (p.class!=1 || c>=160) && (p.class!=2 || c<=159)
              && (p.class!=3 || c>=144) && (p.class!=4 || c<=143)
              && (p.v<=0x1f_ffff ==> q.v==64*p.v as int+c-128) && q.class==0 && q.left+1==p.left
    }
{
    if !continuation(c,p.class){None}
    else{Some(Pending{v:push(p.v,c),left:p.left-1,class:0})}
}
#[inline(always)]
fn utf_bytes(c:u32)->(r:([u8;4],usize))
    ensures r.1==encoded_width(c,true),r.1<=4,(r.1==0)==(c>0x10ffff || 0xd800<=c<=0xdfff),c<128 ==> r.1==1,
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

spec fn utf2(a:u8,b:u8)->Option<u32> {
    if 194<=a<=223 && 128<=b<=191 {Some((64*(a-192)+(b-128)) as u32)} else {None}
}
spec fn utf3(a:u8,b:u8,c:u8)->Option<u32> {
    if 224<=a<=239 && 128<=b<=191 && 128<=c<=191 && (a!=224 || b>=160) && (a!=237 || b<=159) {
        Some((4096*(a-224)+64*(b-128)+(c-128)) as u32)
    } else {None}
}
spec fn utf4(a:u8,b:u8,c:u8,d:u8)->Option<u32> {
    if 240<=a<=244 && 128<=b<=191 && 128<=c<=191 && 128<=d<=191 && (a!=240 || b>=144) && (a!=244 || b<=143) {
        Some((262144*(a-240)+4096*(b-128)+64*(c-128)+(d-128)) as u32)
    } else {None}
}
/// The character of two bytes, as start() and feed() give it.
#[inline(always)]
fn two(a:u8,b:u8)->(r:Option<u32>)
    requires 194<=a<=223
    ensures r==utf2(a,b),
{if b>=128&&b<=191 {Some((a-192) as u32*64+(b-128) as u32)} else {None}}
/// The character of three bytes, as start() and feed() give it: neither too
/// long an encoding nor a surrogate.
#[inline(always)]
fn three(a:u8,b:u8,c:u8)->(r:Option<u32>)
    requires 224<=a<=239
    ensures r==utf3(a,b,c),
{
    #[cfg(target_arch = "aarch64")]
    {
        let pair=((b as u16)<<8)|c as u16;
        proof {
            assert((((b as u16)<<8)|c as u16)&0xc0c0==0x8080 <==>
                (128<=b<=191 && 128<=c<=191)) by(bit_vector);
        }
        if pair&0xc0c0!=0x8080 {return None;}
    }
    #[cfg(target_arch = "x86_64")]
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
verus! {
#[inline(always)]
fn err()->(r:usize)
    ensures r==ERR
{set_errno(84);ERR}

/// At most n bytes are looked at, or the string ends before.
spec fn reaches(src:Span<'_,u8>,n:usize)->bool {
    src.rest().len()<src.left() || n<=src.left()
}
/// What the result r says about the bytes: an error, all n are a part of a
/// character, or the length of a character, where 0 is the one of the zero.
spec fn converted(rest:Seq<u8>,n:usize,r:usize)->bool {
    r==ERR || (r==MORE && n<=rest.len())
        || (r<=4 && r<=n && r<=rest.len() && (r==0 ==> rest.len()==0))
}
/// One character of at most n bytes, and what the caller gets as its result.
fn decode(src:&Span<'_,u8>,n:usize,word:&mut u32,utf:bool)->(r:(usize,u32))
    requires reaches(*src,n),
    ensures converted(src.rest(),n,r.0),
        r.0==ERR ==> *final(word)==0,
        r.0==MORE && n>0 ==> n<4 && *final(word)>=0x80000000,
        n==0 ==> r==(MORE,0u32) && *final(word)==*old(word),
        n>0 && *old(word)==0 && src.rest().len()==0 ==> r==(0usize,0u32) && *final(word)==0,
        n>0 && *old(word)==0 && src.rest().len()>0 && src.rest()[0]<128 ==>
            r==(1usize,src.rest()[0] as u32) && *final(word)==0,
        *old(word)==0 && r.0<=4 ==> *final(word)==0,
        *old(word)==0 && r.0==1 ==> r.1 as i32==unit_of(src.rest()[0]) && (!utf || src.rest()[0]<128),
        *old(word)==0 && 2<=r.0<=4 ==> utf && {
            let s=src.rest();
            Some(r.1)==match r.0 {
                2=>utf2(s[0],s[1]),
                3=>utf3(s[0],s[1],s[2]),
                _=>utf4(s[0],s[1],s[2],s[3]),
            }
        },
{
    proof {src.limits();}
    if n==0 {
        return (MORE,0);
    }
    let mut i=0;
    let mut p;
    if *word<0x80000000 {
        let c=src.item(0);
        if c<128||!utf {
            return (if c!=0 {1} else {0},unit(c));
        }
        p=start(c);
        if p.left==0 {
            *word=0;
            return (err(),0);
        }
        // A complete input needs no saved state. Check each byte before reading the next.
        if (p.left as usize)<n {
            *word=0;
            let Some(q)=feed(p,src.item(1)) else {return (err(),0)};
            if q.left==0 {return (2,q.v);}
            let Some(t)=feed(q,src.item(2)) else {return (err(),0)};
            if t.left==0 {return (3,t.v);}
            let Some(last)=feed(t,src.item(3)) else {return (err(),0)};
            return (4,last.v);
        }
        i=1;
    } else {
        p=unpack(*word);
    }
    while i<n&&p.left!=0
        invariant reaches(*src,n),src.rest().len()<=src.left(),i<=n,i<=src.rest().len(),i+p.left<=4,p.left<=3,p.class<=4,
            p.left==0 ==> i>0,
            *old(word)==0 ==> src.rest().len()>0 && src.rest()[0]>=128 && i+p.left>n,
        decreases n-i,
    {
        let c=src.item(i);
        match feed(p,c) {
            Some(q)=>p=q,
            None=>{
                *word=0;
                return (err(),0);
            }
        }
        i+=1;
    }
    if p.left!=0 {
        if p.v>32767||p.left>3||p.class>4 {
            *word=0;
            return (err(),0);
        }
        *word=pack(p);
        return (MORE,0);
    }
    *word=0;
    (i,p.v)
}
global layout i32 is size==4,align==4;
global layout u16 is size==2,align==2;
proof fn layouts()
    ensures vstd::layout::align_of::<u16>()==2,vstd::layout::size_of::<u16>()==2,
        vstd::layout::align_of::<u8>()==1,vstd::layout::align_of::<i32>()==4,
        vstd::layout::size_of::<i32>()==4,
{
    broadcast use {vstd::layout::layout_of_primitives,vstd::layout::align_of_u8};
}
/// Both locale modes decode an initial ASCII byte identically, including NUL.
/// # Safety
/// `d` is null or has room for one character.
#[inline(always)]
unsafe fn initial_ascii(d:*mut i32,src:&Span<'_,u8>,word:u32)->(r:Option<usize>)
    requires src.left()>0,d@.addr!=0 ==> d@.addr%4==0 && d@.addr+4<=usize::MAX
    ensures r==if word!=0 {None} else if src.rest().len()==0 {Some(0usize)}
        else if src.rest()[0]<128 {Some(1usize)} else {None}
{
    let c=src.item(0);
    if c>=128 || word!=0 {return None;}
    if d.addr()!=0 {
        proof {layouts();}
        // SAFETY: one output character as in receive.
        let mut to=unsafe {Room::new(d,1)};
        to.set(0,c as i32);
        assert(to.all()[0].value()==c as i32);
    }
    Some(if c==0 {0} else {1})
}

/// # Safety
/// `d` is null or has room for one character. `s` is null, or the bytes up to the
/// first zero, but at most `n`, have a value and do not change.
#[inline(always)]
unsafe fn receive(d:*mut i32,s:*const u8,n:usize,word:&mut u32,utf:bool)->usize
    requires d@.addr!=0 ==> d@.addr%4==0 && d@.addr+4<=usize::MAX,n!=0 ==> s@.addr<usize::MAX,
{
    proof {layouts();}
    if s.addr()==0 {
        if *word!=0 {
            *word=0;
            return err();
        }
        return 0;
    }
    let src=unsafe {Span::new(s,n)};
    let (r,c)=decode(&src,n,word,utf);
    if r<=4&&d.addr()!=0 {
        let mut to=unsafe {Room::new(d,1)};
        to.set(0,c as i32);
    }
    r
}

/// The n characters from place `at` on have a value, and no others changed.
spec fn filled(now:Seq<MemContents<i32>>,old:Seq<MemContents<i32>>,at:int,n:int)->bool {
    now.len()==old.len() && forall|i:int| 0<=i<now.len() ==>
        if at<=i<at+n {(#[trigger] now[i]).is_init()} else {now[i]==old[i]}
}
/// Four ASCII bytes, with no write if a byte is zero or not ASCII.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn ascii4<const COUNTING:bool>(to:&mut Room<'_,i32>,at:usize,src:&Span<'_,u8>,i:usize,Ghost(bytes):Ghost<usize>,a:u8)->(ok:bool)
    requires reaches(*src,bytes),i+4<=bytes,i<src.rest().len(),a==src.rest()[i as int],0<a<128,
        !COUNTING ==> at+4<=old(to).all().len(),
    ensures ok ==> i+4<=src.rest().len() && forall|k:int| i<=k<i+4 ==> 0<(#[trigger] src.rest()[k])<128,
        (!ok || COUNTING) ==> final(to).all()==old(to).all(),
        ok && !COUNTING ==> final(to).all().len()==old(to).all().len(),
        ok && !COUNTING ==> forall|k:int| 0<=k<old(to).all().len() ==> #[trigger] final(to).all()[k]==
            if at<=k<at+4 {MemContents::Init(src.rest()[i+k-at] as i32)} else {old(to).all()[k]},
{
    let b=src.item(i+1);
    if b==0||b>=128 {return false;}
    let c=src.item(i+2);
    if c==0||c>=128 {return false;}
    let d=src.item(i+3);
    if d==0||d>=128 {return false;}
    assert forall|k:int| i<=k<i+4 implies 0<(#[trigger] src.rest()[k])<128 by {
        assert(k==i || k==i+1 || k==i+2 || k==i+3);
    }
    if !COUNTING {
        proof {to.fits();}
        to.set(at,a as i32);
        to.set(at+1,b as i32);
        to.set(at+2,c as i32);
        to.set(at+3,d as i32);
    }
    true
}
/// The C locale converts each nonzero byte independently.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn run_bytes<const COUNTING:bool>(to:&mut Room<'_,i32>,from:usize,src:&Span<'_,u8>,bytes:usize,room:usize)->(used:usize)
    requires reaches(*src,bytes),!COUNTING ==> from+room<=old(to).all().len(),
    ensures used<=bytes,used<=src.rest().len(),used<=room,
        used==bytes || used==room || used==src.rest().len(),
        filled(final(to).all(),old(to).all(),from as int,if COUNTING {0} else {used as int}),
        !COUNTING ==> forall|k:int| 0<=k<used ==> #[trigger] final(to).all()[from+k]==
            MemContents::Init(unit_of(src.rest()[k])),
{
    proof {src.limits();to.fits();}
    let cap=if bytes<room {bytes} else {room};
    let ghost first=to.all();
    let mut i=0;
    while i<cap
        invariant reaches(*src,bytes),src.rest().len()<=src.left(),cap==bytes || cap==room,cap<=bytes,cap<=room,
            i<=cap,i<=src.rest().len(),first==old(to).all(),
            !COUNTING ==> from+room<=to.all().len()<=usize::MAX,
            filled(to.all(),first,from as int,if COUNTING {0} else {i as int}),
            !COUNTING ==> forall|k:int| 0<=k<i ==> #[trigger] to.all()[from+k]==
                MemContents::Init(unit_of(src.rest()[k])),
        decreases cap-i,
    {
        let c=src.item(i);
        if c==0 {return i;}
        if !COUNTING {
            to.set(from+i,unit(c) as i32);
        }
        i+=1;
    }
    i
}
/// Decode four bytes without reading past the terminating NUL.
#[inline(always)]
fn four(src:&Span<'_,u8>,i:usize,Ghost(bytes):Ghost<usize>,a:u8)->(r:Option<u32>)
    requires reaches(*src,bytes),i+4<=bytes,i<src.rest().len(),240<=a<=244,
    ensures r==if i+4<=src.rest().len() {
        utf4(a,src.rest()[i+1],src.rest()[i+2],src.rest()[i+3])
    } else {None::<u32>},
{
    let p=feed(start(a),src.item(i+1))?;
    let p=feed(p,src.item(i+2))?;
    let p=feed(p,src.item(i+3))?;
    Some(p.v)
}

#[inline(never)]
fn uniform_prefix<const COUNTING:bool,const WIDTH:usize>(to:&mut Room<'_,i32>,from:usize,src:&Span<'_,u8>,bytes:usize,room:usize)->(made:usize)
    requires WIDTH==2 || WIDTH==4,reaches(*src,bytes),!COUNTING ==> from+room<=old(to).all().len(),
    ensures made<=room,WIDTH*made<=bytes,WIDTH*made<=src.rest().len(),
        filled(final(to).all(),old(to).all(),from as int,if COUNTING {0} else {made as int}),
{
    proof {src.limits();to.fits();}
    let cap=room.min(bytes/WIDTH);
    let ghost first=to.all();
    let mut made=0;
    while made<cap
        invariant WIDTH==2 || WIDTH==4,reaches(*src,bytes),src.rest().len()<=src.left(),
            made<=cap<=room,WIDTH*cap<=bytes,WIDTH*made<=src.rest().len(),first==old(to).all(),
            !COUNTING ==> from+room<=to.all().len()<=usize::MAX,
            filled(to.all(),first,from as int,if COUNTING {0} else {made as int}),
        decreases cap-made,
    {
        let used=made*WIDTH;
        let c=src.item(used);
        let v=if WIDTH==2 {
            if c<194||c>=224 {break;}
            two(c,src.item(used+1))
        } else {
            if c<240||c>244 {break;}
            four(src,used,Ghost(bytes),c)
        };
        let Some(v)=v else {break;};
        if !COUNTING {to.set(from+made,v as i32);}
        made+=1;
    }
    made
}
/// Convert complete characters from the initial state on. Return the bytes read
/// and the characters written, or only counted.
/// Stop at a complete character boundary: after a uniform prefix, at a zero
/// or invalid/incomplete input, or when room is used up. The caller can pass
/// that position to decode, which alone sets errors and states.
#[inline(always)]
fn run<const COUNTING:bool>(to:&mut Room<'_,i32>,from:usize,src:&Span<'_,u8>,bytes:usize,room:usize,utf:bool)->(r:(usize,usize))
    requires reaches(*src,bytes),!COUNTING ==> from+room<=old(to).all().len(),
    ensures r.0<=bytes,r.0<=src.rest().len(),r.1<=room,r.1<=r.0<=4*r.1,
        filled(final(to).all(),old(to).all(),from as int,if COUNTING {0} else {r.1 as int}),
{
    if utf && bytes>=8 && room>=8 {
        proof {src.limits();}
        let first=src.item(0);
        if 194<=first&&first<224 {
            let made=uniform_prefix::<COUNTING,2>(to,from,src,bytes,room);
            if made!=0 {return (made*2,made);}
        } else if 240<=first&&first<=244 {
            let made=uniform_prefix::<COUNTING,4>(to,from,src,bytes,room);
            if made!=0 {return (made*4,made);}
        }
    }
    #[cfg(target_arch = "aarch64")]
    return if utf {run_inner::<COUNTING>(to,from,src,bytes,room,true)}
    else {run_inner::<COUNTING>(to,from,src,bytes,room,false)};
    #[cfg(target_arch = "x86_64")]
    run_inner::<COUNTING>(to,from,src,bytes,room,utf)
}
#[cfg_attr(target_arch = "aarch64", inline(always))]
#[cfg_attr(target_arch = "x86_64", inline(never))]
fn run_inner<const COUNTING:bool>(to:&mut Room<'_,i32>,from:usize,src:&Span<'_,u8>,bytes:usize,room:usize,utf:bool)->(r:(usize,usize))
    requires reaches(*src,bytes),!COUNTING ==> from+room<=old(to).all().len(),
    ensures r.0<=bytes,r.0<=src.rest().len(),r.1<=room,r.1<=r.0<=4*r.1,
        filled(final(to).all(),old(to).all(),from as int,if COUNTING {0} else {r.1 as int}),
{
    #[cfg(target_arch = "x86_64")]
    if !utf {
        let used=run_bytes::<COUNTING>(to,from,src,bytes,room);
        return (used,used);
    }
    proof {src.limits();}
    proof {to.fits();}
    let ghost first=to.all();
    let mut used=0;
    #[cfg(target_arch = "x86_64")]
    let mut made={
        let cap=if bytes<room {bytes} else {room};
        while cap-used>=4
            invariant reaches(*src,bytes),src.rest().len()<=src.left(),used<=cap,cap<=bytes,cap<=room,
                used<=src.rest().len(),first==old(to).all(),
                !COUNTING ==> from+room<=to.all().len()<=usize::MAX,
                filled(to.all(),first,from as int,if COUNTING {0} else {used as int}),
            decreases cap-used,
        {
            let a=src.item(used);
            if a==0||a>=128 {break;}
            if !ascii4::<COUNTING>(to,if COUNTING {0} else {from+used},src,used,Ghost(bytes),a) {break;}
            used+=4;
        }
        used
    };
    #[cfg(target_arch = "aarch64")]
    let mut made=0;
    while used<bytes&&made<room
        invariant reaches(*src,bytes),src.rest().len()<=src.left(),used<=bytes,used<=src.rest().len(),made<=room,made<=used<=4*made,first==old(to).all(),
            !COUNTING ==> from+room<=to.all().len()<=usize::MAX,filled(to.all(),first,from as int,if COUNTING {0} else {made as int}),
        decreases bytes-used,
    {
        let c=src.item(used);
        if c==0 {
            break;
        }
        if c<128||!utf {
            #[cfg(target_arch = "x86_64")]
            let plain=1;
            #[cfg(target_arch = "aarch64")]
            let mut plain=1;
            #[cfg(target_arch = "aarch64")]
            // A single ASCII byte before a multibyte character needs no block scan.
            if bytes-used>=16&&room-made>=16&&(!utf || src.item(used+1)<128)
                &&src.address(used).addr()%4096<=4080 {
                plain=if utf {wide16::ascii(src,used)} else {wide16::text(src,used)};
                if plain==16 {
                    if !COUNTING {
                        wide16::widen(to,from+made,src,used);
                    }
                    used+=16;
                    made+=16;
                    continue;
                }
            }
            #[cfg(target_arch = "aarch64")]
            if plain>=4 {
                if !COUNTING {
                    wide16::widen_part(to,from+made,src,used,plain);
                }
                used+=plain;
                made+=plain;
                continue;
            }
            if !COUNTING {
                let place=from+made;
                to.set(place,unit(c) as i32);
                #[cfg(target_arch = "aarch64")]
                if plain>1 {to.set(place+1,unit(src.item(used+1)) as i32);}
                #[cfg(target_arch = "aarch64")]
                if plain>2 {to.set(place+2,unit(src.item(used+2)) as i32);}
            }
            used+=plain;
            made+=plain;
            continue;
        }
        #[cfg(target_arch = "aarch64")]
        let (v,width)=if c<224 {
            if c<194||bytes-used<2 {break;}
            let Some(v)=two(c,src.item(used+1)) else {break;};
            (v,2)
        } else if c<240 {
            if bytes-used<3 {break;}
            let b=src.item(used+1);
            if b<128 {break;}
            let Some(v)=three(c,b,src.item(used+2)) else {break;};
            (v,3)
        } else {
            if c>244||bytes-used<4 {break;}
            let Some(v)=four(src,used,Ghost(bytes),c) else {break;};
            (v,4)
        };
        #[cfg(target_arch = "x86_64")]
        if bytes-used>=2&&c>=194&&c<240 {
            let b=src.item(used+1);
            let v;
            if c<224 {
                let Some(two)=two(c,b) else {break};
                v=two;
                used+=2;
            } else {
                if bytes-used<3 {break;}
                if b<128 {
                    break;
                }
                let Some(three)=three(c,b,src.item(used+2)) else {break};
                v=three;
                used+=3;
            }
            if !COUNTING {
                to.set(from+made,v as i32);
            }
            made+=1;
            continue;
        }
        #[cfg(target_arch = "x86_64")]
        let (v,width)={
            let q=start(c);
            if q.left==0||bytes-used<=q.left as usize {break;}
            let Some(v)=four(src,used,Ghost(bytes),c) else {break;};
            (v,4)
        };
        if !COUNTING {
            to.set(from+made,v as i32);
        }
        used+=width;
        made+=1;
    }
    (used,made)
}
#[inline(always)]
fn encode(c:u32,utf:bool)->(r:([u8;4],usize))
    ensures r.1==encoded_width(c,utf),r.1<=4,c==0 ==> r.1==1,
{
    if !utf {
        return match ascii_back(c) {
            Some(b)=>([b,0,0,0],1),
            None=>([0;4],0),
        };
    }
    utf_bytes(c)
}
/// Stores the n bytes of a character.
#[inline(always)]
fn emit(to:&mut Room<'_,u8>,from:usize,out:[u8;4],n:usize)
    requires from+n<=old(to).all().len(),n<=4,
    ensures final(to).all().len()==old(to).all().len(),
        forall|i:int| 0<=i<old(to).all().len() ==> #[trigger] final(to).all()[i]==
            if from<=i<from+n {MemContents::Init(out@[i-from])} else {old(to).all()[i]},
{
    proof {to.fits();}
    if n>0 {to.set(from,out[0]);}
    if n>1 {to.set(from+1,out[1]);}
    if n>2 {to.set(from+2,out[2]);}
    if n>3 {to.set(from+3,out[3]);}
}
/// # Safety
/// `d` has room for the bytes of the character.
#[inline(always)]
unsafe fn send(d:*mut u8,c:i32,utf:bool)->usize
    requires d@.addr!=0,d@.addr+4<=usize::MAX,
{
    let (out,n)=encode(c as u32,utf);
    if n==0 {
        return err();
    }
    proof {super::caller::layouts();}
    let mut to=unsafe {Room::new(d,n)};
    emit(&mut to,0,out,n);
    n
}

/// The first n bytes have a value.
spec fn written<T>(all:Seq<MemContents<T>>,n:int)->bool {
    n<=all.len() && forall|i:int| 0<=i<n ==> (#[trigger] all[i]).is_init()
}
spec fn add_count(n:int,tail:int)->int {if tail<0 {-1} else {n+tail}}
/// Bytes needed for the source without its NUL, or -1 if it cannot be encoded.
spec fn byte_count(s:Seq<i32>,utf:bool)->int
    decreases s.len(),
{
    if s.len()==0 {0} else {
        let c=s[0];
        let width=if c<0 {0usize} else {encoded_width(c as u32,utf)};
        if width==0 {-1} else {add_count(width as int,byte_count(s.skip(1),utf))}
    }
}
proof fn count_head(s:Seq<i32>,c:i32,u:u32,utf:bool,k:usize)
    requires s.len()>0,s[0]==c,u==c as u32,k==encoded_width(u,utf),
    ensures byte_count(s,utf)==if k==0 {-1int} else {add_count(k as int,byte_count(s.skip(1),utf))},
{
    if c<0 {
        assert(u>=0x80000000) by(bit_vector) requires c<0,u==c as u32;
    }
}
/// The width of the first `k` characters, or -1 if one of them has no encoding.
spec fn width_of_first(s:Seq<i32>,k:int,utf:bool)->int {byte_count(s.take(k),utf)}
proof fn width_of_all(s:Seq<i32>,utf:bool)
    ensures width_of_first(s,s.len() as int,utf)==byte_count(s,utf),
{assert(s.take(s.len() as int)=~=s);}
proof fn count_through(s:Seq<i32>,at:int,utf:bool,k:usize)
    requires 0<=at<s.len(),0<k==encoded_width(s[at] as u32,utf),byte_count(s.take(at),utf)>=0,
    ensures byte_count(s.take(at+1),utf)==byte_count(s.take(at),utf)+k,
    decreases at,
{
    let before=s.take(at);
    let through=s.take(at+1);
    if at==0 {
        let c=s[at];
        assert(through[0]==c);
        count_head(through,c,c as u32,utf,k);
        assert(through.skip(1).len()==0);
    } else {
        let c=s[0];
        let w=encoded_width(c as u32,utf);
        assert(before[0]==c && through[0]==c);
        count_head(before,c,c as u32,utf,w);
        count_head(through,c,c as u32,utf,w);
        let tail=s.skip(1);
        assert(before.skip(1)=~=tail.take(at-1));
        assert(through.skip(1)=~=tail.take(at));
        assert(tail[at-1]==s[at]);
        count_through(tail,at-1,utf,k);
    }
}
spec fn unencodable(s:Seq<i32>,utf:bool,offset:int)->bool {
    let at=offset/4;
    offset==4*at && 0<=at<s.len() && encoded_width(s[at] as u32,utf)==0
}
spec fn room_stops(s:Seq<i32>,utf:bool,offset:int,room:int)->bool {
    let at=offset/4;
    &&& offset==4*at && 0<=at<=s.len()
    &&& 0<=room<(if at==s.len() {1int} else {encoded_width(s[at] as u32,utf) as int})
}
/// A string of characters as bytes. `next` becomes the place of the first one
/// that is not converted, or null behind the last.
#[inline(always)]
fn narrow<const COUNTING:bool>(mut to:Room<'_,u8>,source:Text<'_,i32>,n:usize,utf:bool,next:&mut *const i32)->(r:usize)
    requires !COUNTING ==> to.all().len()==n,
    ensures COUNTING ==> *final(next)==*old(next),!COUNTING ==> r==ERR || r<=n,
        COUNTING ==> r as int==if byte_count(source.rest(),utf)<0 {ERR as int} else {byte_count(source.rest(),utf)},
        !COUNTING && source.start()>0 && (*final(next))@.addr==0 ==> r<n && r==byte_count(source.rest(),utf),
        !COUNTING && r!=ERR && (*final(next))@.addr!=0 ==>
            r==width_of_first(source.rest(),((*final(next))@.addr-source.start())/4,utf),
        !COUNTING && (r==ERR || (*final(next))@.addr!=0) ==>
            source.start()<=(*final(next))@.addr<=source.start()+4*source.rest().len(),
        !COUNTING && r==ERR ==> unencodable(source.rest(),utf,(*final(next))@.addr-source.start()),
        !COUNTING && r!=ERR && (*final(next))@.addr!=0 ==> r==n ||
            room_stops(source.rest(),utf,(*final(next))@.addr-source.start(),n-r),
{
    broadcast use vstd::layout::layout_of_primitives;
    let counting=COUNTING;
    proof {source.limits();}
    let mut src=source.span();
    let mut i=0;
    let ghost most=source.rest().len();
    while counting||i<n
        invariant counting==COUNTING,!counting ==> to.all().len()==n && i<=n && written(to.all(),i as int),
            i<=4*(most-src.rest().len()),4*(most+1)<=usize::MAX,counting ==> *next==*old(next),
            counting ==> byte_count(source.rest(),utf)==add_count(i as int,byte_count(src.rest(),utf)),
            src.rest().len()<src.left(),src.rest()==source.rest().skip(most-src.rest().len()),
            width_of_first(source.rest(),most-src.rest().len(),utf)==i,
            src.start()==source.start()+4*(most-src.rest().len()),most==source.rest().len(),
            super::caller::width::<i32>()==4,
        decreases src.rest().len(),
    {
        let c=src.item(0);
        let plain=(c as u32).wrapping_sub(1);
        if plain<127 {
            assert(1<=c<=127) by(bit_vector) requires plain==(c as u32).wrapping_sub(1),plain<127;
            proof {
                count_head(src.rest(),c,c as u32,utf,1);
                count_through(source.rest(),most-src.rest().len(),utf,1);
            }
            if !counting {
                to.set(i,c as u8);
            }
            i+=1;
            src.advance(1);
            continue;
        }
        if c==0 {
            proof {width_of_all(source.rest(),utf);}
            if !counting {
                to.set(i,0);
                *next=null();
                assert(written(to.all(),i+1));
            }
            return i;
        }
        let (out,k)=encode(c as u32,utf);
        proof {count_head(src.rest(),c,c as u32,utf,k);}
        if k==0 {
            if !counting {
                *next=src.address(0);
            }
            return err();
        }
        if !counting {
            if k>n-i {
                *next=src.address(0);
                return i;
            }
            emit(&mut to,i,out,k);
        }
        proof {count_through(source.rest(),most-src.rest().len(),utf,k);}
        i+=k;
        src.advance(1);
    }
    *next=src.address(0);
    i
}
/// Characters up to a zero or the bound as bytes. `next` as in narrow.
#[inline(always)]
fn narrow_part(mut to:Room<'_,u8>,counting:bool,source:Span<'_,i32>,wide:usize,bytes:usize,utf:bool,next:&mut *const i32)->(r:usize)
    requires !counting ==> to.all().len()==bytes,source.left()==wide,
    ensures counting ==> *final(next)==*old(next),!counting ==> r==ERR || r<=bytes,
        counting ==> r as int==if byte_count(source.rest(),utf)<0 {ERR as int} else {byte_count(source.rest(),utf)},
        !counting && source.start()>0 && (*final(next))@.addr==0 ==> r<bytes && r==byte_count(source.rest(),utf),
        !counting && r!=ERR && (*final(next))@.addr!=0 ==>
            r==width_of_first(source.rest(),((*final(next))@.addr-source.start())/4,utf),
        !counting && (r==ERR || (*final(next))@.addr!=0) ==>
            source.start()<=(*final(next))@.addr<=source.start()+4*source.rest().len(),
        !counting && r==ERR ==> unencodable(source.rest(),utf,(*final(next))@.addr-source.start()),
        !counting && r!=ERR && (*final(next))@.addr!=0 ==>
            (*final(next))@.addr==source.start()+4*wide ||
            room_stops(source.rest(),utf,(*final(next))@.addr-source.start(),bytes-r),
{
    broadcast use vstd::layout::layout_of_primitives;
    let mut src=source;
    let ghost limit=wide;
    let mut wide=wide;
    let mut i=0;
    proof {src.limits();src.room();}
    let ghost most=src.rest().len();
    while wide!=0
        invariant !counting ==> to.all().len()==bytes && i<=bytes && written(to.all(),i as int),
            src.left()==wide<=limit,src.rest().len()==most-(limit-wide),src.rest().len()<=wide,
            src.rest()==source.rest().skip(limit-wide),width_of_first(source.rest(),limit-wide,utf)==i,
            src.start()==source.start()+4*(limit-wide),most==source.rest().len(),
            super::caller::width::<i32>()==4,
            i<=4*(most-src.rest().len()),4*most<=usize::MAX,counting ==> *next==*old(next),
            counting ==> byte_count(source.rest(),utf)==add_count(i as int,byte_count(src.rest(),utf)),
        ensures counting ==> wide==0, !counting ==> wide==0 ||
            room_stops(source.rest(),utf,src.start()-source.start(),bytes-i),
        decreases wide,
    {
        let c=src.item(0);
        let n=if (c as u32)<128 {
            if !counting {
                if i==bytes {
                    break;
                }
                to.set(i,c as u8);
            }
            1
        } else {
            let (out,n)=encode(c as u32,utf);
            if n==0 {
                proof {count_head(src.rest(),c,c as u32,utf,n);}
                if !counting {
                    *next=src.address(0);
                }
                return err();
            }
            if !counting {
                if n>bytes-i {
                    break;
                }
                emit(&mut to,i,out,n);
            }
            n
        };
        if c==0 {
            proof {width_of_all(source.rest(),utf);}
            if !counting {
                *next=null();
            }
            return i;
        }
        proof {
            count_head(src.rest(),c,c as u32,utf,n);
            count_through(source.rest(),limit-wide,utf,n);
        }
        i+=n;
        src.advance(1);
        wide-=1;
    }
    if !counting {
        *next=src.address(0);
    }
    i
}
/// A string of bytes as characters. `next` as in narrow. When counting, the
/// caller supplies a copy of the conversion state.
#[inline(always)]
fn widen<const COUNTING:bool>(mut to:Room<'_,i32>,src:Text<'_,u8>,n:usize,state:&mut u32,utf:bool,next:&mut *const u8)->(r:usize)
    requires !COUNTING ==> to.all().len()==n,src.rest().len()<usize::MAX,src.start()>0,
    ensures COUNTING ==> *final(next)==*old(next),!COUNTING ==> r==ERR || r<=n,
        COUNTING && !utf && *old(state)==0 ==> r==src.rest().len() && *final(state)==0,
        !COUNTING && r==ERR ==> *final(state)==0,
        !COUNTING ==> if (*final(next))@.addr==0 {r<n} else {
            &&& src.start()<=(*final(next))@.addr<=src.start()+src.rest().len()
            &&& r!=ERR ==> r==n && r<=(*final(next))@.addr-src.start()<=4*r
        },
{
    broadcast use vstd::layout::layout_of_primitives;
    // As in musl, a count in the initial C locale is just the byte length.
    if COUNTING&&!utf&&*state==0 {
        return src.slice().len();
    }
    let mut p=src.span();
    let ghost most=p.rest().len();
    let ghost start=src.start();
    assert(super::caller::width::<u8>()==1);
    let mut i=0;
    while COUNTING||i<n
        invariant !COUNTING ==> to.all().len()==n && i<=n && written(to.all(),i as int),
            p.start()==start+most-p.rest().len(),start>0,most==src.rest().len(),start==src.start(),
            super::caller::width::<u8>()==1,
            i<=most-p.rest().len()<=4*i,most<usize::MAX,p.rest().len()<p.left(),COUNTING ==> *next==*old(next),
            COUNTING && !utf ==> *old(state)!=0,
        decreases p.rest().len(),
    {
        if *state==0 {
            let (used,made)=run::<COUNTING>(&mut to,i,&p,usize::MAX,if COUNTING {usize::MAX} else {n-i},utf);
            p.advance(used);
            i+=made;
            if !COUNTING&&i==n {
                *next=p.address(0);
                return i;
            }
            // The run stopped inside the string. The state is initial.
            if p.item(0)==0 {
                if !COUNTING {
                    to.set(i,0);
                    *next=null();
                }
                return i;
            }
        }
        // decode stops on the first invalid (including embedded terminator
        // during a pending sequence); no read can cross the terminating NUL.
        let (k,c)=decode(&p,4,state,utf);
        if k==ERR||k==MORE {
            if !COUNTING {
                *next=p.address(0);
                *state=0;
            }
            return if k==MORE {err()} else {k};
        }
        if !COUNTING {
            to.set(i,c as i32);
        }
        if k==0 {
            if !COUNTING {
                *next=null();
            }
            return i;
        }
        i+=1;
        p.advance(k);
    }
    if !COUNTING {
        *next=p.address(0);
    }
    i
}
/// Bytes up to a zero or the bound as characters. `next` as in narrow.
#[inline(always)]
fn widen_part<const COUNTING:bool>(mut to:Room<'_,i32>,src:Span<'_,u8>,limit:usize,wide:usize,state:&mut u32,utf:bool,next:&mut *const u8)->(r:usize)
    requires !COUNTING ==> to.all().len()==wide,src.left()==limit,src.start()>0,src.rest().len()<usize::MAX,
    ensures COUNTING ==> *final(next)==*old(next),!COUNTING ==> r==ERR || r<=wide,
        r==ERR ==> *final(state)==0,
        !COUNTING && (*final(next))@.addr==0 ==> r<wide,
        !COUNTING && (*final(next))@.addr!=0 ==> src.start()<=(*final(next))@.addr<=src.start()+src.rest().len(),
        !COUNTING && (*final(next))@.addr!=0 && r!=ERR ==> ((*final(next))@.addr==src.start()+limit || r==wide),
        !COUNTING && (*final(next))@.addr!=0 && r!=ERR ==> r<=(*final(next))@.addr-src.start()<=4*r+3,
        !COUNTING && (*final(next))@.addr>src.start()+4*r && r!=ERR ==>
            (*final(next))@.addr==src.start()+limit && *final(state)>=0x80000000,
{
    broadcast use vstd::layout::layout_of_primitives;
    let mut p=src;
    let mut bytes=limit;
    let ghost most=limit;
    let ghost start=src.start();
    let ghost len=src.rest().len();
    assert(super::caller::width::<u8>()==1);
    let mut i=0;
    while bytes!=0&&(COUNTING||i<wide)
        invariant !COUNTING ==> to.all().len()==wide && i<=wide && written(to.all(),i as int),
            p.left()==bytes<=most,p.rest().len()==len-(most-bytes),p.start()==start+most-bytes,
            start==src.start(),start>0,len==src.rest().len()<usize::MAX,most==limit,most==src.left(),
            super::caller::width::<u8>()==1,i<=most-bytes<=4*i,COUNTING ==> *next==*old(next),
        decreases bytes,
    {
        if *state==0 {
            let (used,made)=run::<COUNTING>(&mut to,i,&p,bytes,if COUNTING {usize::MAX} else {wide-i},utf);
            p.advance(used);
            bytes-=used;
            i+=made;
            if bytes==0||!COUNTING&&i==wide {
                if !COUNTING {
                    *next=p.address(0);
                }
                return i;
            }
        }
        let (k,c)=decode(&p,bytes,state,utf);
        if k==ERR {
            if !COUNTING {
                *next=p.address(0);
            }
            return ERR;
        }
        if k==MORE {
            if !COUNTING {
                *next=p.address(bytes);
            }
            return i;
        }
        if !COUNTING {
            to.set(i,c as i32);
        }
        if k==0 {
            if !COUNTING {
                *next=null();
            }
            return i;
        }
        i+=1;
        p.advance(k);
        bytes-=k;
    }
    if !COUNTING {
        *next=p.address(0);
    }
    i
}
}
/// # Safety
/// C mbrtowc pointers, initialized conversion state, and serialization of implicit state.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbrtowc(d: *mut i32, s: *const u8, n: usize, st: *mut State) -> usize {
    static OWN: AtomicU32 = AtomicU32::new(0);
    // SAFETY: the contract.
    unsafe {
        with_state(st, &OWN, |w| {
            if n != 0
                && !s.is_null()
                && let Some(r) = initial_ascii(d, &Span::new(s, n), *w)
            {
                return r;
            }
            receive(d, s, n, w, mode())
        })
    }
}
/// # Safety
/// See mbrtowc.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbrlen(s: *const u8, n: usize, st: *mut State) -> usize {
    static OWN: AtomicU32 = AtomicU32::new(0);
    // SAFETY: the contract.
    unsafe { with_state(st, &OWN, |w| receive(null_mut(), s, n, w, mode())) }
}
/// # Safety
/// A non-null pointer refers to initialized mbstate_t storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbsinit(st: *const State) -> i32 {
    // SAFETY: the contract.
    initial(unsafe { st.as_ref() }.map(|st| st.word))
}
/// # Safety
/// Valid C mbtowc arguments.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbtowc(d: *mut i32, s: *const u8, n: usize) -> i32 {
    if s.is_null() {
        return 0;
    }
    // SAFETY: the contract.
    let r = unsafe { receive(d, s, n, &mut 0, mode()) };
    if r == MORE {
        return err() as i32;
    }
    r as i32
}
/// # Safety
/// Valid C mblen arguments.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mblen(s: *const u8, n: usize) -> i32 {
    // SAFETY: the contract.
    unsafe { mbtowc(null_mut(), s, n) }
}
/// # Safety
/// Non-null destination has capacity for the selected locale's maximum character length.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcrtomb(d: *mut u8, c: i32, _st: *mut State) -> usize {
    if d.is_null() {
        return 1;
    }
    // SAFETY: the contract.
    unsafe { send(d, c, mode()) }
}
/// # Safety
/// See wcrtomb.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wctomb(d: *mut u8, c: i32) -> i32 {
    if d.is_null() {
        return 0;
    }
    // SAFETY: the contract.
    unsafe { wcrtomb(d, c, null_mut()) as i32 }
}
verus! {
/// The room of a destination that may be null.
///
/// # Safety
/// If `d` is not null, the caller lends `n` writable elements exclusively for `'a`.
#[inline(always)]
unsafe fn target<'a,T>(d:*mut T,n:usize)->(r:Room<'a,T>)
    requires d@.addr!=0 ==> super::caller::lendable(d,n as int),
    ensures r.all().len()==if d@.addr==0 {0int} else {n as int}, r.start()==d@.addr,
{
    // SAFETY: a room of no elements does not use the pointer.
    unsafe {Room::new(d,if d.addr()==0 {0} else {n})}
}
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
    // `SIZE_MAX` for "large enough" is more than an array has.
    let n = extent(n);
    // SAFETY: the contract.
    let (to, next) = unsafe { (target(d, n), &mut *src) };
    // SAFETY: the contract.
    let from = unsafe { Text::wide(*next) };
    let utf = mode();
    if d.is_null() {
        narrow::<true>(to, from, n, utf, next)
    } else {
        narrow::<false>(to, from, n, utf, next)
    }
}
/// # Safety
/// Input is valid C wide string, output storage has C restrict extent.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcstombs(d: *mut u8, src: *const i32, n: usize) -> usize {
    let mut p = src;
    // SAFETY: the contract.
    unsafe { wcsrtombs(d, &mut p, n, null_mut()) }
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
    let n = extent(n);
    // SAFETY: the contract.
    let (to, next, kept) = unsafe { (target(d, n), &mut *src, st.as_mut()) };
    // SAFETY: the contract.
    let from = unsafe { Text::bytes(*next) };
    let mut state = kept.as_ref().map_or(0, |st| st.word);
    if d.is_null() {
        return widen::<true>(to, from, n, &mut state, mode(), next);
    }
    let r = widen::<false>(to, from, n, &mut state, mode(), next);
    if let Some(st) = kept {
        st.word = state;
    }
    r
}
/// # Safety
/// Valid C input and destination for mbstowcs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbstowcs(d: *mut i32, src: *const u8, n: usize) -> usize {
    let mut p = src;
    // SAFETY: the contract.
    unsafe { mbsrtowcs(d, &mut p, n, null_mut()) }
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
        return null_mut();
    }
    let lock = locale_map::lock();
    // SAFETY: the contract.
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
        let mut chosen = [None; locale_map::CATEGORIES];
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
    let maps: [_; locale_map::CATEGORIES] = core::array::from_fn(locale_ext::global_map);
    let [first, ..] = maps;
    if maps.iter().all(|map| locale_map::same(*map, first)) {
        return locale_map::label(first).cast_mut();
    }
    let out = &raw mut JOINED;
    // SAFETY: the lock excludes other writers, and C forbids to use the last
    // result from here on.
    let out = unsafe { &mut *out };
    locale_map::join(out, &maps.map(locale_map::title));
    out.as_mut_ptr().cast()
}
/// # Safety
/// Source pointer, conversion state, destination and extents follow C
/// mbsnrtowcs; use of the implicit state is serialized.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mbsnrtowcs(
    d: *mut i32,
    src: *mut *const u8,
    bytes: usize,
    wide: usize,
    st: *mut State,
) -> usize {
    static OWN: AtomicU32 = AtomicU32::new(0);
    let wide = extent(wide);
    // SAFETY: the contract.
    let (to, next) = unsafe { (target(d, wide), &mut *src) };
    if next.is_null() {
        return 0;
    }
    // SAFETY: the contract.
    let from = unsafe { Span::new(*next, bytes) };
    let read = |state: &mut u32| {
        if d.is_null() {
            return widen_part::<true>(to, from, bytes, wide, state, mode(), next);
        }
        widen_part::<false>(to, from, bytes, wide, state, mode(), next)
    };
    // SAFETY: the contract.
    unsafe { with_state(st, &OWN, read) }
}
/// # Safety
/// Source pointer, conversion state, destination and extents follow C wcsnrtombs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsnrtombs(
    d: *mut u8,
    src: *mut *const i32,
    wide: usize,
    bytes: usize,
    _st: *mut State,
) -> usize {
    let bytes = extent(bytes);
    // SAFETY: the contract.
    let (to, next) = unsafe { (target(d, bytes), &mut *src) };
    if next.is_null() {
        return 0;
    }
    // SAFETY: the contract.
    let from = unsafe { Span::new(*next, wide) };
    narrow_part(to, d.is_null(), from, wide, bytes, mode(), next)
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

#[cfg(target_arch = "aarch64")]
#[allow(dead_code)]
#[path = "../../velc-ffi/src/lanes.rs"]
mod lanes;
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
    // SAFETY: the contract.
    unsafe { receive(dst, src, n, &mut *state, utf) }
}
/// # Safety
/// dst has at least four initialized writable byte slots.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_stream_mb_encode(dst: *mut u8, wc: i32, utf: bool) -> usize {
    // SAFETY: the contract.
    unsafe { send(dst, wc, utf) }
}

#[path = "uchar.rs"]
mod uchar;

#[cfg(kani)]
#[path = "../../../verification/bounded/mb.rs"]
mod bounded;
