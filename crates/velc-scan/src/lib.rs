//! The byte scanf family: one engine over a terminated string or a FILE. The
//! order of effects is that of musl: a directive reads, then allocates, then
//! stores. Formats, arguments and destinations are the caller's obligation.
#![allow(clippy::manual_range_contains)]
use super::caller::{Cells, Room, Text};
use core::ffi::{c_char, c_void};
use core::ptr::null_mut;
use vstd::prelude::*;
#[cfg(kani)]
#[path = "../../../verification/bounded/scan.rs"]
mod bounded;
mod item;
mod real;
mod text;
use item::{Chars, Item, Source};
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn __velc_wscan_lock(f: *mut c_void) -> bool;
    fn __velc_wscan_unlock(f: *mut c_void, used: usize, locked: bool);
    fn __velc_wscan_start(f: *mut c_void, out: *mut *const u8) -> isize;
    fn __velc_scan_refill(f: *mut c_void, used: usize, out: *mut *const u8) -> usize;
    static stdin: *mut c_void;
}
#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy)]
#[repr(C)]
pub struct VaList {
    gp: u32,
    fp: u32,
    overflow: *const usize,
    saved: *const usize,
}
#[cfg(target_arch = "x86_64")]
const _: () = assert!(core::mem::size_of::<VaList>() == 24);
#[cfg(target_arch = "x86_64")]
impl VaList {
    unsafe fn take(&mut self) -> *mut u8 {
        if self.gp < 48 {
            let (slot, next) = gp_step(self.gp);
            let p = unsafe { self.saved.add(slot as usize).read() };
            self.gp = next;
            p as *mut u8
        } else {
            let p = unsafe { self.overflow.read() };
            self.overflow = unsafe { self.overflow.add(1) };
            p as *mut u8
        }
    }
}
#[cfg(target_arch = "aarch64")]
/// The cursor of velc-base, with what this unit reads from it.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct VaList(super::arch::VaList);
#[cfg(target_arch = "aarch64")]
impl VaList {
    unsafe fn take(&mut self) -> *mut u8 {
        // SAFETY: the scan format promises another pointer argument.
        unsafe { self.0.general().cast::<*mut u8>().read() }
    }
}
verus! {
const EINVAL:i32=22;
const ERANGE:i32=34;
/// Append a digit to a field width, which stops at the largest int.
fn width_digit(old:usize,d:u8)->(r:usize)
    requires old<=i32::MAX,d<10
    ensures r<=i32::MAX,
        r==if old*10+d<=i32::MAX{old*10+d}else{i32::MAX as int}
{
    let x=(old as u64)*10+d as u64;
    if x<=i32::MAX as u64{x as usize}else{i32::MAX as usize}
}
/// Whether an item of `count` bytes may take another one.
#[inline(always)]
fn admits(width:usize,count:usize)->(r:bool)
    ensures r==(width==0 || count<width)
{width==0 || count<width}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn gp_step(offset:u32)->(r:(u32,u32))
    requires offset<48
    ensures r.0==offset/8,r.0<6,r.1==offset+8
{(offset/8,offset+8)}
#[inline(always)]
fn space(c:u8)->(r:bool) ensures r==(9<=c<=13 || c==32)
{c>=9&&c<=13 || c==32}
#[inline(always)]
fn decode(c:u8)->(r:u64)
    ensures r==if 48<=c<=57 {(c-48) as u64}
      else if 65<=c<=90 {(c-55) as u64}
      else if 97<=c<=122 {(c-87) as u64} else {36u64}
{
    if c>=48&&c<=57 {(c-48) as u64}
    else if c>=65&&c<=90 {(c-55) as u64}
    else if c>=97&&c<=122 {(c-87) as u64}
    else {36}
}
/// Append a digit to a number that stays at the maximum once it overflowed.
#[inline(always)]
fn accum(a:u64,over:bool,base:u64,d:u64)->(r:(u64,bool))
    requires 2<=base<=36,d<base,over ==> a==u64::MAX
    ensures r.1==(over || (a as int)*(base as int)+d>u64::MAX as int),
    r.0==if r.1 {u64::MAX as int}else{(a as int)*(base as int)+d}
{
    assert((a as int)*(base as int)<=36*(u64::MAX as int)) by(nonlinear_arith)
        requires 0<=a<=u64::MAX,2<=base<=36;
    let x=(a as u128)*(base as u128)+(d as u128);
    if over||x>u64::MAX as u128{(u64::MAX,true)}else{(x as u64,false)}
}
pub open spec fn amount(digits:Seq<u64>,base:int)->int
    decreases digits.len()
{if digits.len()==0{0}else{amount(digits.drop_last(),base)*base+digits.last()}}
/// The number that the digits so far spell, or the maximum beyond it.
struct Sum {value:u64,over:bool,base:u64,digits:Ghost<Seq<u64>>}
impl Sum {
    spec fn wf(self)->bool {
        let a=amount(self.digits@,self.base as int);
        &&& 2<=self.base<=36
        &&& 0<=a
        &&& self.over==(a>u64::MAX)
        &&& self.value==if self.over{u64::MAX as int}else{a}
    }
    #[inline(always)]
    fn new(base:u64)->(r:Self)
        requires 2<=base<=36
        ensures r.wf(),r.base==base,r.digits@==Seq::<u64>::empty()
    {Self{value:0,over:false,base,digits:Ghost(Seq::empty())}}
    #[inline(always)]
    fn push(&mut self,d:u64)
        requires old(self).wf(),d<old(self).base
        ensures final(self).wf(),final(self).base==old(self).base,
            final(self).digits@==old(self).digits@.push(d)
    {
        let ghost before=amount(self.digits@,self.base as int);
        let ghost base=self.base as int;
        let (value,over)=accum(self.value,self.over,self.base,d);
        proof {
            let next=self.digits@.push(d);
            assert(next.drop_last()=~=self.digits@);
            assert(amount(next,base)==before*base+d);
            assert(before*base>=before) by(nonlinear_arith) requires before>=0,base>=2;
        }
        self.value=value;
        self.over=over;
        self.digits=Ghost(self.digits@.push(d));
    }
    /// Below this cutoff even a final nine fits without a wide multiply.
    #[inline(always)]
    fn decimal(&mut self, d: u64)
        requires old(self).wf(), old(self).base == 10, old(self).value < 1844674407370955161, d < 10,
        ensures final(self).wf(), final(self).base == 10, !final(self).over,
            final(self).digits@ == old(self).digits@.push(d),
    {
        proof {
            let next = self.digits@.push(d);
            assert(next.drop_last() =~= self.digits@);
            assert(amount(next, 10) == self.value * 10 + d);
        }
        self.value = self.value * 10 + d;
        self.digits = Ghost(self.digits@.push(d));
    }
    /// A sign does not change the maximum that stands for an overflow.
    #[inline(always)]
    fn signed(self,negative:bool)->(r:u64)
        requires self.wf()
        ensures ({
            let a=amount(self.digits@,self.base as int);
            r==if a>u64::MAX{u64::MAX as int}else if negative&&a>0{0x1_0000_0000_0000_0000-a}else{a}
        })
    {if negative&&!self.over&&self.value!=0{u64::MAX-self.value+1}else{self.value}}
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Size {Byte,Short,Int,Long,LongLong,Extended}
/// A conversion that needs no length modifier in front to be known.
fn listed(c:u8)->(r:bool)
    ensures r==(c==100||c==105||c==111||c==117||c==120||c==88||c==112||c==110||c==115||c==83||c==99||c==67
        ||c==91||c==97||c==65||c==101||c==69||c==102||c==70||c==103||c==71)
{
    matches!(c,b'd'|b'i'|b'o'|b'u'|b'x'|b'X'|b'p'|b'n'|b's'|b'S'|b'c'|b'C'
        |b'['|b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')
}
/// Size and length of the modifier at `first`, which may be empty. None if
/// there is neither a modifier nor a conversion.
fn modifier(first:u8,second:u8)->(r:Option<(Size,usize)>)
    ensures
        r.is_some() ==> r.unwrap().1<=2,
        r.is_some() && r.unwrap().1==2 ==> second!=0,
        first==104 ==> r==Some(if second==104{(Size::Byte,2usize)}else{(Size::Short,1usize)}),
        first==108 ==> r==Some(if second==108{(Size::LongLong,2usize)}else{(Size::Long,1usize)}),
        first==106 ==> r==Some((Size::LongLong,1usize)),
        first==122||first==116 ==> r==Some((Size::Long,1usize)),
        first==76 ==> r==Some((Size::Extended,1usize)),
        first==0||first==37 ==> r.is_none(),
        r.is_some() && r.unwrap().1==0 ==> r.unwrap().0==Size::Int
{
    match first {
        b'h'=>Some(if second==b'h'{(Size::Byte,2)}else{(Size::Short,1)}),
        b'l'=>Some(if second==b'l'{(Size::LongLong,2)}else{(Size::Long,1)}),
        b'j'=>Some((Size::LongLong,1)),
        b'z'|b't'=>Some((Size::Long,1)),
        b'L'=>Some((Size::Extended,1)),
        _=>if listed(first){Some((Size::Int,0))}else{None},
    }
}
/// Base of an integer conversion; 0 takes it from the prefix.
fn radix(c:u8)->(r:Option<u64>)
    ensures r==(if c==105{Some(0u64)}else if c==111{Some(8u64)}else if c==100||c==117{Some(10u64)}
        else if c==120||c==88||c==112{Some(16u64)}else{None})
{match c{b'i'=>Some(0),b'o'=>Some(8),b'd'|b'u'=>Some(10),b'x'|b'X'|b'p'=>Some(16),_=>None}}
#[inline(always)]
fn fail(count:i32,input:bool)->(r:i32)
    ensures r==if input&&count==0 {-1i32}else{count}
{if input&&count==0 {-1}else{count}}
#[inline(always)]
fn observed(s:&[u8],i:usize)->(r:u8)
    requires i<s@.len()
    ensures r==s@[i as int]
{match s.get(i){Some(x)=>*x,None=>0}}
/// 0: no character, 1: more bytes needed, 2: a character.
fn decode_outcome(code:usize)->(r:u8)
    ensures r<=2,
        (r==0)==(code==usize::MAX),
        (r==1)==(code==usize::MAX-1),
{if code==usize::MAX{0}else if code==usize::MAX-1{1}else{2}}
/// Units of new storage: one more than a counted item, or 31.
fn alloc_initial(chars:Option<usize>)->(r:Option<usize>)
    ensures chars.is_none() ==> r==Some(31usize),
        chars.is_some() ==> r.is_some()==(chars.unwrap()<usize::MAX),
        chars.is_some() && r.is_some() ==> r.unwrap()==chars.unwrap()+1
{
    match chars {
        None=>Some(31),
        Some(n)=>if n<usize::MAX{Some(n+1)}else{None},
    }
}
fn alloc_extend(cap:usize)->(r:Option<usize>)
    ensures r.is_some()==(2*cap+1<=isize::MAX),
        r.is_some() ==> cap<r.unwrap() && r.unwrap()==2*cap+1
{if cap<=(isize::MAX as usize-1)/2{Some(2*cap+1)}else{None}}
/// Bytes of `n` units.
fn alloc_extent(n:usize,wide:bool)->(r:Option<usize>)
    ensures r.is_some()==(0<n && n*(if wide{4int}else{1int})<=isize::MAX),
        r.is_some() ==> r.unwrap()==n*(if wide{4int}else{1int})
{
    if n==0 || n>(if wide{isize::MAX as usize/4}else{isize::MAX as usize}){None}
    else if wide{Some(n*4)}else{Some(n)}
}
}
verus! {
/// Byte `k` of a string, which a zero ends.
#[inline(always)]
fn at(s:&[u8],k:usize)->(r:u8)
    ensures k<s@.len() ==> r==s@[k as int],k>=s@.len() ==> r==0
{if k<s.len() {s[k]} else {0}}
#[verifier::external_body]
fn errno(e:i32) {
    // SAFETY: the runtime owns one slot for each thread.
    unsafe {__errno_location().write(e)};
}
/// Why a scan stops: only the first one can make the result -1.
#[derive(Clone,Copy,PartialEq,Eq)]
enum Fail {Input,Match}
global layout u16 is size==2,align==2;
global layout u32 is size==4,align==4;
global layout u64 is size==8,align==8;
/// The bytes of an object of this size.
spec fn extent(size:Size)->int {
    match size {Size::Byte=>1,Size::Short=>2,Size::Int=>4,Size::Long=>8,Size::LongLong=>8,Size::Extended=>16}
}
/// A destination can be null, or an object of this size is there.
spec fn fits(d:*mut u8,size:Size)->bool {
    d@.addr==0 || d@.addr as int%extent(size)==0 && d@.addr+extent(size)<=usize::MAX
}
/// Nothing is stored in a null destination or for `L`.
///
/// # Safety
/// `d` is null or an object of this size, which nobody else uses.
unsafe fn store(d:*mut u8,size:Size,v:u64)
    requires fits(d,size)
{
    if d.addr()==0 {return;}
    proof {super::caller::layouts();}
    match size {
        Size::Byte=>{
            let mut to=unsafe {Room::new(d,1)};
            to.set(0,v as u8);
        }
        Size::Short=>{
            let mut to=unsafe {Room::new(d as *mut u16,1)};
            to.set(0,v as u16);
        }
        Size::Int=>{
            let mut to=unsafe {Room::new(d as *mut u32,1)};
            to.set(0,v as u32);
        }
        Size::Long|Size::LongLong=>{
            let mut to=unsafe {Room::new(d as *mut u64,1)};
            to.set(0,v);
        }
        Size::Extended=>{}
    }
}
#[repr(C)]
#[derive(Clone,Copy)]
struct FloatValue {mant:u64,se:u64}
/// Store a long double.
///
/// # Safety
/// `d` is an object of 16 bytes, which nobody else uses.
#[cfg(target_arch = "aarch64")]
unsafe fn store_extended(d:*mut u8,val:FloatValue)
    requires d@.addr!=0,fits(d,Size::Extended)
{
    let mut to=unsafe {Room::new(d as *mut u64,2)};
    to.set(0,val.mant);
    to.set(1,val.se);
}
/// Store a long double: 80 bits. The six bytes behind them stay, as with x87.
///
/// # Safety
/// `d` is an object of 16 bytes, which nobody else uses.
#[cfg(target_arch = "x86_64")]
unsafe fn store_extended(d:*mut u8,val:FloatValue)
    requires d@.addr!=0,fits(d,Size::Extended)
{
    proof {super::caller::layouts();}
    let mut low=unsafe {Room::new(d as *mut u64,1)};
    low.set(0,val.mant);
    let mut high=unsafe {Room::new(d.with_addr(d.addr()+8) as *mut u16,1)};
    high.set(0,val.se as u16);
}
/// # Safety
/// As for `store`.
unsafe fn write_fp(dest:*mut u8,size:Size,val:FloatValue)
    requires fits(dest,size)
{
    if dest.addr()==0 {return;}
    match size {
        Size::Extended=>unsafe {store_extended(dest,val)},
        _=>unsafe {store(dest,size,val.mant)},
    }
}
/// The value of a digit, or 36.
#[inline(always)]
fn worth(b:i32)->(r:u64)
    ensures r<=36
{if b<0 {36} else {decode(b as u8)}}

/// Read the open item as an integer. An unfinished `0x` leaves errno alone.
/// Blanks can only be in front if reading failed while they were skipped.
#[verifier::exec_allows_no_decreases_clause]
fn integer<S:Source>(c:&mut Item<S>,base:u64)->Result<u64,Fail>
    requires base==0 || 2<=base<=36
{
    let mut base=base;
    let mut b=c.solid();
    let negative=b==45;
    if negative || b==43 {b=c.get();}
    if (base==0 || base==16) && b==48 {
        b=c.get();
        if b|32==120 {
            b=c.get();
            if worth(b)>=16 {
                c.unget();
                return Err(Fail::Match);
            }
            base=16;
        } else if base==0 {
            base=8;
        }
    } else {
        if base==0 {base=10;}
        if worth(b)>=base {
            c.unget();
            errno(EINVAL);
            return Err(Fail::Match);
        }
    }
    let mut sum=Sum::new(base);
    if base == 10 {
        loop
            invariant sum.wf(), sum.base == 10, base == 10, !sum.over,
        {
            if b < 48 || b > 57 {
                c.unget();
                return Ok(sum.signed(negative));
            }
            if sum.value >= 1844674407370955161 { break; }
            sum.decimal((b - 48) as u64);
            b = c.get();
        }
    }
    loop
        invariant sum.wf(),sum.base==base
    {
        let d=worth(b);
        if d>=base {break;}
        sum.push(d);
        b=c.get();
    }
    c.unget();
    if sum.over {errno(ERANGE);}
    Ok(sum.signed(negative))
}
/// Read the open item as the number that `code` names and store it.
///
/// # Safety
/// As for `store`; a pointer has the size of `long`.
unsafe fn number<S:Source>(c:&mut Item<S>,code:u8,size:Size,dest:*mut u8)->Result<(),Fail>
    requires fits(dest,if code==112{Size::Long}else{size})
{
    let Some(base)=radix(code) else {
        let value=real::value(c,size,dest.addr()!=0)?;
        unsafe {write_fp(dest,size,value)};
        return Ok(());
    };
    let size=if code==112 {Size::Long} else {size};
    let value=integer(c,base)?;
    unsafe {store(dest,size,value)};
    Ok(())
}

struct Spec {
    /// An argument by number, counted from the next one, which stays next.
    position:Option<u8>,
    discard:bool,
    width:usize,
    allocate:bool,
    size:Size,
    code:u8,
}
spec fn plain_integer(code: u8) -> bool { code == 100 || code == 117 || code == 105 }

/// Parse the text after a percent sign up to the position of its conversion.
/// That may be any character after a length modifier.
fn directive(f:&[u8],p:&mut usize)->(r:Option<Spec>)
    requires *old(p)<=f@.len()<usize::MAX,forall|i:int| 0<=i<f@.len() ==> #[trigger] f@[i]!=0
    ensures *old(p)<=*final(p)<=f@.len(),r.is_some() ==> *old(p)<f@.len(),
        r.is_some() ==> (r.unwrap().code==0)==(*final(p)==f@.len()),
        ({
            let i = *old(p) as int;
            let long = i < f@.len() && f@[i] == 108;
            let j = if long { i + 1 } else { i };
            j < f@.len() && plain_integer(f@[j]) ==> r == Some(Spec {
                position: None, discard: false, width: 0, allocate: false,
                size: if long { Size::Long } else { Size::Int }, code: f@[j],
            }) && *final(p) == j
        }),
{
    let d=at(f,*p);
    // Plain integer conversions have no argument number, width or allocation.
    let long = d == 108;
    let code = if long { at(f,*p+1) } else { d };
    if code == 100 || code == 117 || code == 105 {
        if long { *p += 1; }
        return Some(Spec { position: None, discard: false, width: 0, allocate: false,
            size: if long { Size::Long } else { Size::Int }, code });
    }
    let discard=d==42;
    let mut position=None;
    if discard {
        *p+=1;
    } else if d>=48&&d<=57&&at(f,*p+1)==36 {
        position=Some(d-48);
        *p+=2;
    }
    let mut width=0;
    let mut c=at(f,*p);
    while c>=48&&c<=57
        invariant *old(p)<=*p<=f@.len()<usize::MAX,width<=i32::MAX,
            *p<f@.len() ==> c==f@[*p as int],*p==f@.len() ==> c==0
        decreases f@.len()-*p
    {
        width=width_digit(width,c-48);
        *p+=1;
        c=at(f,*p);
    }
    let allocate=c==109;
    if allocate {*p+=1;}
    let first=at(f,*p);
    let second=if *p<f.len() {at(f,*p+1)} else {0};
    let (mut size,length)=modifier(first,second)?;
    *p+=length;
    let mut code=at(f,*p);
    if code==83||code==67 {
        code+=32;
        size=Size::Long;
    }
    Some(Spec{position,discard,width,allocate,size,code})
}

/// The arguments of a call: a pointer for each conversion that stores.
#[repr(transparent)]
#[verifier::external_body]
pub struct Args(VaList);
impl Args {
    /// The next argument.
    ///
    /// # Safety
    /// The caller gave another pointer.
    #[verifier::external_body]
    unsafe fn next(&mut self)->*mut u8 {
        // SAFETY: the contract.
        unsafe {self.0.take()}
    }
    /// The same arguments from the next one on.
    #[verifier::external_body]
    #[inline(always)]
    fn again(&self)->Self {Self(self.0)}
    /// The argument `position` places on, where zero is one. The next one stays next.
    ///
    /// # Safety
    /// The caller gave as many more pointers.
    unsafe fn numbered(&self,position:u8)->*mut u8 {
        let mut args=self.again();
        let mut i=1;
        while i<position
            decreases position-i
        {
            unsafe {args.next()};
            i+=1;
        }
        unsafe {args.next()}
    }
}

/// Recognize a leading decimal without measuring the rest of the format.
#[inline(always)]
fn leading_decimal<S: Source>(c: &mut Item<S>, f: &Text<u8>) -> (r: Option<(Size, usize, usize, u64)>)
    ensures r.is_none() ==> *final(c) == *old(c),
        r.is_some() ==> ({
            let (size, n, _, _) = r.unwrap();
            &&& n <= f.rest().len()
            &&& f.rest()[0] == 37
            &&& (n == 2 && size == Size::Int || n == 3 && size == Size::Long && f.rest()[1] == 108)
            &&& (f.rest()[n - 1] == 100 || f.rest()[n - 1] == 117)
        }),
{
    if *f.peek() != 37 { return None; }
    let first = f.char_at(1);
    let long = first == 108;
    let code = if long { f.char_at(2) } else { first };
    if code != 100 && code != 117 { return None; }
    let (n, value) = c.decimal_field(0)?;
    Some((if long { Size::Long } else { Size::Int }, if long { 3 } else { 2 }, n, value))
}

pub open spec fn no_percent(f:Seq<u8>)->bool {
    forall|i:int| 0<=i<f.len() ==> #[trigger] f[i]!=37
}

/// Follow the format.
///
/// # Safety
/// The arguments are pointers to what the format names, big enough for each
/// item, and nobody else uses these objects.
unsafe fn scan<S:Source>(c:&mut Item<S>,input:Text<u8>,args:&mut Args,matches:&mut i32)->(r:Result<(),Fail>)
    requires input.rest().len()<usize::MAX,forall|i:int| 0<=i<input.rest().len() ==> #[trigger] input.rest()[i]!=0
    ensures *old(matches)==0 && input.rest().len()<=u32::MAX ==> 0<=2 * *final(matches)<=input.rest().len(),
        no_percent(input.rest()) ==> *final(matches)==*old(matches) && *final(args)==*old(args),
        input.rest().len()==0 ==> r is Ok && *final(c)==*old(c),
{
    // Every counted directive spends at least the percent and one more byte.
    let mut format=input;
    let mut p:usize=0;
    let mut read:usize=0;
    if let Some((size, len, n, value)) = leading_decimal(c, &format) {
        let dest = unsafe { args.next() };
        unsafe { promised(dest, Ghost(size)) };
        unsafe { store(dest, size, value) };
        if dest.addr() != 0 { *matches = matches.wrapping_add(1); }
        read = n;
        format.pass(len);
        if *format.peek() == 0 { return Ok(()); }
    }
    let f = format.slice();
    while p<f.len()
        invariant p<=f@.len()<usize::MAX,forall|i:int| 0<=i<f@.len() ==> #[trigger] f@[i]!=0,
            f@.len()<=input.rest().len(),
            *old(matches)==0 && input.rest().len()<=u32::MAX ==> 0<=2 * *matches<=input.rest().len()-f@.len()+p,
            no_percent(input.rest()) ==> f@==input.rest() && *matches==*old(matches) && *args==*old(args),
            input.rest().len()==0 ==> *c==*old(c),
        decreases f@.len()-p
    {
        let ghost start=p;
        let b=at(f,p);
        if space(b) {
            while space(at(f,p))
                invariant start<=p<=f@.len()<usize::MAX
                decreases f@.len()-p
            {p+=1;}
            read=read.wrapping_add(c.skip());
            continue;
        }
        p+=1;
        if b!=37||at(f,p)==37 {
            c.open(0);
            let got=if b==37 {
                p+=1;
                c.solid()
            } else {
                c.get()
            };
            if got!=b as i32 {
                c.unget();
                return Err(if got<0 {Fail::Input} else {Fail::Match});
            }
            read=read.wrapping_add(c.taken());
            continue;
        }
        let Some(spec)=directive(f,&mut p) else {return Err(Fail::Input);};
        let size=spec.size;
        let code=spec.code;
        let mut width=spec.width;
        let dest=if spec.discard {
            null_mut()
        } else if let Some(position)=spec.position {
            unsafe {args.numbered(position)}
        } else {
            unsafe {args.next()}
        };
        if p<f.len() {p+=1;}
        let decimal = if code == 100 || code == 117 { c.decimal_field(width) } else { None };
        if let Some((n, value)) = decimal {
            unsafe { promised(dest, Ghost(size)) };
            unsafe { store(dest, size, value) };
            read = read.wrapping_add(n);
            if dest.addr() != 0 { *matches = matches.wrapping_add(1); }
            continue;
        }
        if code==110 {
            unsafe {number_read(dest,size,read)};
            continue;
        }
        if code==99 {
            if width==0 {width=1;}
        } else if code!=91 {
            read=read.wrapping_add(c.skip());
        }
        c.open(width);
        if c.get()<0 {return Err(Fail::Input);}
        c.unget();
        if code==99||code==115||code==91 {
            let mut set=text::Set::all();
            if code==115 {
                set.drop_blanks();
            } else if code==91 {
                let Some(end)=set.parse(f,p) else {return Err(Fail::Input);};
                p=end+1;
            }
            let chars=if code==99 {Some(width)} else {None};
            let allocate=spec.allocate&&dest.addr()!=0;
            if allocate {
                unsafe {promised(dest,Ghost(Size::Long))};
            } else {
                unsafe {promised(dest,Ghost(if size is Long {Size::Int} else {Size::Byte}))};
            }
            proof {super::caller::layouts();}
            unsafe {text::field(c,&set,chars,matches!(size,Size::Long),allocate,dest)}?;
        } else if listed(code) {
            unsafe {converted(c,code,size,dest)}?;
        }
        // Any other character reads nothing and counts as a match.
        read=read.wrapping_add(c.taken());
        if dest.addr()!=0 {*matches=matches.wrapping_add(1);}
    }
    Ok(())
}
/// The object that an argument points to, or the array for the characters of an item.
///
/// # Safety
/// The caller gave null or an object of the size that the format names, and for %c, %s
/// and %[ as many of them as the item needs. So the address is a multiple of the
/// alignment of its type. The pointer comes out of the argument list, so nothing here can
/// show that: if the program breaks it, the contract is false and proves anything.
#[verifier::external_body]
#[inline(always)]
unsafe fn promised(dest:*mut u8,Ghost(size):Ghost<Size>)
    ensures fits(dest,size),dest@.addr!=0 ==> text::enough(dest,extent(size))
{let _=dest;}
/// %n.
///
/// # Safety
/// As for `promised`.
#[inline(always)]
unsafe fn number_read(dest:*mut u8,size:Size,read:usize) {
    unsafe {promised(dest,Ghost(size))};
    unsafe {store(dest,size,read as u64)};
}
/// A number of the format.
///
/// # Safety
/// As for `promised`.
#[inline(always)]
unsafe fn converted<S:Source>(c:&mut Item<S>,code:u8,size:Size,dest:*mut u8)->Result<(),Fail> {
    unsafe {promised(dest,Ghost(if code==112 {Size::Long} else {size}))};
    unsafe {number(c,code,size,dest)}
}
}
const _: () = assert!(core::mem::size_of::<FloatValue>() == 16);
verus! {
/// # Safety
/// `f` is a string and `args` a list of what it names.
unsafe fn run<S: Source>(source: S, f: Text<u8>, args: &mut Args) -> (r: i32)
    requires f.rest().len() < usize::MAX,
    ensures f.rest().len() <= u32::MAX ==> -1 <= r && 2 * r <= f.rest().len(),
        no_percent(f.rest()) ==> (r == -1 || r == 0) && *final(args) == *old(args),
        f.rest().len() == 0 ==> r == 0,
{
    let _span = f.span();
    proof { _span.apart(); }
    let mut matches = 0;
    // SAFETY: the contract.
    let end = unsafe { scan(&mut Item::new(source), f, args, &mut matches) };
    fail(matches, matches!(end, Err(Fail::Input)))
}
}

verus! {
/// A FILE held exclusively until the last window is committed.
#[verifier::external_body]
struct Stream(*mut c_void);

struct Reader<'a> {
    stream: Stream,
    locked: bool,
    bytes: &'a [u8],
    used: usize,
}
impl<'a> Reader<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool { self.used <= self.bytes@.len() }
}
impl Reader<'_> {
    /// B8: end the old loan before stdio consumes it or calls the backend.
    #[verifier::external_body]
    #[inline(never)]
    fn refill(&mut self)
        requires old(self).used == old(self).bytes@.len(),
        ensures final(self).used == 0,
    {
        self.bytes = &[];
        let mut p = core::ptr::null();
        // SAFETY: the old window is exhausted and the stream is still exclusive.
        let n = unsafe { __velc_scan_refill(self.stream.0, self.used, &mut p) };
        self.used = 0;
        // SAFETY: Buffer::peek gives a slice, also for a failed read.
        self.bytes = unsafe { core::slice::from_raw_parts(p, n) };
    }

    #[inline(always)]
    fn advance(&mut self) -> (r: i32)
        ensures
            final(self).bytes == old(self).bytes,
            if old(self).used < old(self).bytes@.len() {
                r == old(self).bytes@[old(self).used as int] as i32 && final(self).used == old(self).used + 1
            } else { r == -1 && final(self).used == old(self).used },
    {
        if self.used >= self.bytes.len() { return -1; }
        let b = self.bytes[self.used];
        self.used += 1;
        b as i32
    }

    #[inline(always)]
    fn retreat(&mut self)
        ensures final(self).bytes == old(self).bytes,
            old(self).used > 0 ==> final(self).used + 1 == old(self).used,
            old(self).used == 0 ==> final(self).used == 0,
    {
        proof { use_type_invariant(&*self); }
        if self.used > 0 { self.used -= 1; }
    }
}
impl Source for Reader<'_> {
    #[inline(always)]
    closed spec fn unread(&self) -> Seq<u8> { self.bytes@.skip(self.used as int) }
    #[inline(always)]
    fn bound(&self) -> usize {
        proof { use_type_invariant(self); }
        self.bytes.len() - self.used
    }
    #[inline(always)]
    fn byte(&self, i: usize) -> u8 {
        proof { use_type_invariant(self); }
        let _ = self.bytes.len(); // The slice length fits usize, unlike an arbitrary Seq length.
        let b = at(self.bytes, self.used + i);
        assert(i < self.unread().len() ==> b == self.unread()[i as int]);
        b
    }
    #[inline(always)]
    fn consume(&mut self, n: usize) {
        proof { use_type_invariant(&*self); }
        let _ = self.bytes.len();
        self.used += n;
        assert(self.unread() =~= old(self).unread().skip(n as int));
    }
    #[inline(always)]
    fn read(&mut self) -> i32 {
        proof { use_type_invariant(&*self); }
        if self.used == self.bytes.len() { self.refill(); }
        self.advance()
    }
    #[inline(always)]
    fn back(&mut self, _b: u8) { self.retreat(); }
}
}
impl Reader<'_> {
    /// # Safety
    /// The stream is live and only this call uses its buffer while held.
    unsafe fn hold(f: *mut c_void) -> Option<Self> {
        let locked = unsafe { __velc_wscan_lock(f) };
        let mut p = core::ptr::null();
        let n = unsafe { __velc_wscan_start(f, &mut p) };
        if n < 0 {
            unsafe { __velc_wscan_unlock(f, 0, locked) };
            return None;
        }
        // SAFETY: B8. The slice from Buffer::peek ends before refill or unlock.
        let bytes = unsafe { core::slice::from_raw_parts(p, n as usize) };
        Some(Self {
            stream: Stream(f),
            locked,
            bytes,
            used: 0,
        })
    }
}
impl Drop for Reader<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        self.bytes = &[];
        unsafe { __velc_wscan_unlock(self.stream.0, self.used, self.locked) };
    }
}

const _: () = assert!(core::mem::size_of::<Tracked<&Cells<u8>>>() == 0);
verus! {
pub open spec fn length(bytes: Cells<u8>) -> int {
    choose|n: int| super::caller::ends(bytes, n)
}
pub open spec fn supplied(at: *const u8, bytes: Cells<u8>) -> bool {
    &&& super::caller::holds(bytes, at as *mut u8, length(bytes) + 1)
    &&& super::caller::ends(bytes, length(bytes))
}
/// # Safety
/// Valid C input/format, va_list, and pointed-to output objects matching
/// the conversion and sized for the full field.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vsscanf(s: *const u8, f: *const u8, args: &mut Args,
    Tracked(input): Tracked<&Cells<u8>>, Tracked(format): Tracked<&Cells<u8>>) -> (r: i32)
    requires supplied(s, *input), supplied(f, *format),
    ensures length(*format) <= u32::MAX ==> -1 <= r && 2 * r <= length(*format),
        no_percent(super::caller::content(*format, length(*format))) ==>
            (r == -1 || r == 0) && *final(args) == *old(args),
        length(*format) == 0 ==> r == 0,
{
    proof { broadcast use vstd::layout::layout_of_primitives; assert(super::caller::width::<u8>() == 1); }
    let text = Text::known(s, Ghost(length(*input)), Tracked(input));
    let fmt = Text::known(f, Ghost(length(*format)), Tracked(format));
    unsafe { run(Chars::new(text), fmt, args) }
}
}
/// # Safety
/// Live FILE, valid format, va_list and writable destination fields matching the format.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vfscanf(stream: *mut c_void, f: *const c_char, args: *mut VaList) -> i32 {
    let Some(reader) = (unsafe { Reader::hold(stream) }) else {
        return -1;
    };
    unsafe { run(reader, Text::bytes(f.cast()), &mut *args.cast()) }
}
/// # Safety
/// Valid format, va_list, and destination memory; stdin is a live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vscanf(f: *const c_char, args: *mut VaList) -> i32 {
    unsafe { vfscanf(stdin, f, args) }
}

// The numeric items of the wide scanner: 1, 0 without a match, or -1 without
// input. `count` receives the bytes of the item. `size` is 0 plain, 1 hh, 2 h,
// 3 l, 4 ll, 5 L.
core::arch::global_asm!(".hidden __velc_scan_wide_number");
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_scan_wide_number(
    stream: *mut c_void,
    width: usize,
    code: u8,
    size: u8,
    dest: *mut u8,
    count: *mut usize,
) -> i32 {
    let size = match size {
        0 => Size::Int,
        1 => Size::Byte,
        2 => Size::Short,
        3 => Size::Long,
        4 => Size::LongLong,
        _ => Size::Extended,
    };
    let Some(reader) = (unsafe { Reader::hold(stream) }) else {
        return -1;
    };
    let mut c = Item::new(reader);
    let blanks = c.skip();
    c.open(width);
    if c.get() < 0 {
        return -1;
    }
    c.unget();
    match unsafe { number(&mut c, code, size, dest) } {
        Ok(()) => {
            unsafe { count.write(blanks + c.taken()) };
            1
        }
        Err(_) => 0,
    }
}
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    include_str!("../../velc-base/src/arch/va_macro_aarch64.S"),
    include_str!("entry_aarch64.S"),
    ".weak __isoc99_vsscanf",
    ".set __isoc99_vsscanf, vsscanf"
);
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    include_str!("entry.S"),
    ".weak __isoc99_vsscanf",
    ".set __isoc99_vsscanf, vsscanf"
);
