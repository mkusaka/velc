//! The byte scanf family: one engine over a terminated string or a FILE. The
//! order of effects is that of musl: a directive reads, then allocates, then
//! stores. Formats, arguments and destinations are the caller's obligation.
#![allow(clippy::manual_range_contains)]
use core::ffi::{CStr, c_char, c_void};
use vstd::prelude::*;
mod item;
mod real;
mod text;
use item::{Item, Source, Text};
const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn flockfile(f: *mut c_void);
    fn funlockfile(f: *mut c_void);
    /// Let the stream read. Zero if it cannot.
    fn __velc_wscan_start(f: *mut c_void) -> i32;
    fn __velc_wscan_get(f: *mut c_void) -> i32;
    fn __velc_wscan_unget(c: i32, f: *mut c_void);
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
use super::arch::VaList;
#[cfg(target_arch = "aarch64")]
impl VaList {
    unsafe fn take(&mut self) -> *mut u8 {
        // SAFETY: the scan format promises another pointer argument.
        unsafe { self.general().cast::<*mut u8>().read() }
    }
}
verus! {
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
#[inline(always)]
fn at(s: &[u8], k: usize) -> u8 {
    s.get(k).copied().unwrap_or(0)
}
fn errno(e: i32) {
    unsafe { __errno_location().write(e) };
}
/// Why a scan stops: only the first one can make the result -1.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fail {
    Input,
    Match,
}
/// Nothing is stored in a null destination or for `L`.
unsafe fn store(d: *mut u8, size: Size, v: u64) {
    if d.is_null() {
        return;
    }
    match size {
        Size::Byte => unsafe { d.write(v as u8) },
        Size::Short => unsafe { d.cast::<u16>().write(v as u16) },
        Size::Int => unsafe { d.cast::<u32>().write(v as u32) },
        Size::Long | Size::LongLong => unsafe { d.cast::<u64>().write(v) },
        Size::Extended => {}
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
struct FloatValue {
    mant: u64,
    se: u64,
}
const _: () = assert!(core::mem::size_of::<FloatValue>() == 16);

unsafe fn write_fp(dest: *mut u8, size: Size, val: FloatValue) {
    if dest.is_null() {
        return;
    }
    if size != Size::Extended {
        return unsafe { store(dest, size, val.mant) };
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: the binary128 object is 16 writable, possibly unaligned bytes.
    unsafe {
        dest.cast::<[u64; 2]>().write_unaligned([val.mant, val.se]);
    }
    // The SysV object has an 80-bit payload. x87's tbyte store does
    // not clobber the six ABI padding bytes or adjacent C objects.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("fld tbyte ptr [{src}]","fstp tbyte ptr [{dst}]",
        src=in(reg)&val,dst=in(reg)dest,options(nostack,preserves_flags));
    }
}

/// Read the open item as an integer. An unfinished `0x` leaves errno alone.
/// Blanks can only be in front if reading failed while they were skipped.
fn integer<S: Source>(c: &mut Item<S>, mut base: u64) -> Result<u64, Fail> {
    let digit = |b: i32| if b < 0 { 36 } else { decode(b as u8) };
    let mut b = c.solid();
    let negative = b == i32::from(b'-');
    if negative || b == i32::from(b'+') {
        b = c.get();
    }
    if (base == 0 || base == 16) && b == i32::from(b'0') {
        b = c.get();
        if b | 32 == i32::from(b'x') {
            b = c.get();
            if digit(b) >= 16 {
                c.unget();
                return Err(Fail::Match);
            }
            base = 16;
        } else if base == 0 {
            base = 8;
        }
    } else {
        if base == 0 {
            base = 10;
        }
        if digit(b) >= base {
            c.unget();
            errno(EINVAL);
            return Err(Fail::Match);
        }
    }
    let mut sum = Sum::new(base);
    loop {
        let d = digit(b);
        if d >= base {
            break;
        }
        sum.push(d);
        b = c.get();
    }
    c.unget();
    if sum.over {
        errno(ERANGE);
    }
    Ok(sum.signed(negative))
}
/// Read the open item as the number that `code` names and store it.
unsafe fn number<S: Source>(
    c: &mut Item<S>,
    code: u8,
    size: Size,
    dest: *mut u8,
) -> Result<(), Fail> {
    let Some(base) = radix(code) else {
        let value = real::value(c, size, !dest.is_null())?;
        unsafe { write_fp(dest, size, value) };
        return Ok(());
    };
    let size = if code == b'p' { Size::Long } else { size };
    let value = integer(c, base)?;
    unsafe { store(dest, size, value) };
    Ok(())
}

struct Spec {
    /// An argument by number, counted from the next one, which stays next.
    position: Option<u8>,
    discard: bool,
    width: usize,
    allocate: bool,
    size: Size,
    code: u8,
}
impl Spec {
    /// Parse the text after a percent sign up to the position of its
    /// conversion. That may be any character after a length modifier.
    fn parse(f: &[u8], p: &mut usize) -> Option<Self> {
        let discard = at(f, *p) == b'*';
        let mut position = None;
        if discard {
            *p += 1;
        } else if let d @ b'0'..=b'9' = at(f, *p)
            && at(f, *p + 1) == b'$'
        {
            position = Some(d - b'0');
            *p += 2;
        }
        let mut width = 0;
        while let c @ b'0'..=b'9' = at(f, *p) {
            width = width_digit(width, c - b'0');
            *p += 1;
        }
        let allocate = at(f, *p) == b'm';
        if allocate {
            *p += 1;
        }
        let (mut size, length) = modifier(at(f, *p), at(f, *p + 1))?;
        *p += length;
        let mut code = at(f, *p);
        if matches!(code, b'S' | b'C') {
            code |= 32;
            size = Size::Long;
        }
        Some(Self {
            position,
            discard,
            width,
            allocate,
            size,
            code,
        })
    }
}

unsafe fn scan<S: Source>(
    c: &mut Item<S>,
    f: &[u8],
    args: &mut VaList,
    matches: &mut i32,
) -> Result<(), Fail> {
    let mut p = 0;
    let mut read = 0;
    while p < f.len() {
        let b = at(f, p);
        if space(b) {
            while space(at(f, p)) {
                p += 1;
            }
            read += c.skip();
            continue;
        }
        p += 1;
        if b != b'%' || at(f, p) == b'%' {
            c.open(0);
            let got = if b == b'%' {
                p += 1;
                c.solid()
            } else {
                c.get()
            };
            if got != i32::from(b) {
                c.unget();
                return Err(if got < 0 { Fail::Input } else { Fail::Match });
            }
            read += c.count;
            continue;
        }
        let Spec {
            position,
            discard,
            mut width,
            allocate,
            size,
            code,
        } = Spec::parse(f, &mut p).ok_or(Fail::Input)?;
        // SAFETY: the format promises these pointer arguments.
        let dest = if discard {
            core::ptr::null_mut()
        } else if let Some(position) = position {
            let mut args = *args;
            for _ in 1..position {
                unsafe { args.take() };
            }
            unsafe { args.take() }
        } else {
            unsafe { args.take() }
        };
        p += 1;
        match code {
            b'n' => {
                unsafe { store(dest, size, read as u64) };
                continue;
            }
            b'c' => width = width.max(1),
            b'[' => {}
            _ => read += c.skip(),
        }
        c.open(width);
        if c.get() < 0 {
            return Err(Fail::Input);
        }
        c.unget();
        if matches!(code, b'c' | b's' | b'[') {
            let mut set = text::Set::all();
            if code == b's' {
                set.drop_blanks();
            } else if code == b'[' {
                p = set.parse(f, p).ok_or(Fail::Input)? + 1;
            }
            let chars = (code == b'c').then_some(width);
            let allocate = allocate && !dest.is_null();
            text::field(c, &set, chars, size == Size::Long, allocate, dest)?;
        } else if listed(code) {
            unsafe { number(c, code, size, dest) }?;
        }
        // Any other character reads nothing and counts as a match.
        read += c.count;
        if !dest.is_null() {
            *matches = matches.wrapping_add(1);
        }
    }
    Ok(())
}
unsafe fn run<S: Source>(source: S, f: *const c_char, args: *mut VaList) -> i32 {
    let f = unsafe { CStr::from_ptr(f) }.to_bytes();
    let mut matches = 0;
    let end = unsafe { scan(&mut Item::new(source), f, &mut *args, &mut matches) };
    fail(matches, end == Err(Fail::Input))
}

/// A FILE that stays locked.
struct Stream(*mut c_void);
impl Stream {
    unsafe fn hold(f: *mut c_void) -> Self {
        unsafe { flockfile(f) };
        Self(f)
    }
    /// Whether the stream can read at all.
    fn start(&self) -> bool {
        unsafe { __velc_wscan_start(self.0) != 0 }
    }
}
impl Drop for Stream {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe { funlockfile(self.0) };
    }
}
impl Source for &Stream {
    #[inline(always)]
    fn read(&mut self) -> i32 {
        unsafe { __velc_wscan_get(self.0) }
    }
    #[inline(always)]
    fn back(&mut self, b: u8) {
        unsafe { __velc_wscan_unget(i32::from(b), self.0) };
    }
}

/// # Safety
/// Valid C input/format, va_list, and pointed-to output objects matching
/// the conversion and sized for the full field.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vsscanf(s: *const c_char, f: *const c_char, args: *mut VaList) -> i32 {
    unsafe { run(Text(s.cast()), f, args) }
}
/// # Safety
/// Live FILE, valid format, va_list and writable destination fields matching the format.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vfscanf(stream: *mut c_void, f: *const c_char, args: *mut VaList) -> i32 {
    let stream = unsafe { Stream::hold(stream) };
    if !stream.start() {
        return -1;
    }
    unsafe { run(&stream, f, args) }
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
    let stream = unsafe { Stream::hold(stream) };
    if !stream.start() {
        return -1;
    }
    let mut c = Item::new(&stream);
    let blanks = c.skip();
    c.open(width);
    if c.get() < 0 {
        return -1;
    }
    c.unget();
    match unsafe { number(&mut c, code, size, dest) } {
        Ok(()) => {
            unsafe { count.write(blanks + c.count) };
            1
        }
        Err(_) => 0,
    }
}
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    include_str!("../../velc-arch/src/va_macro_aarch64.S"),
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
