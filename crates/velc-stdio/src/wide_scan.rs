//! The wide scanf family, with the order of effects of musl. Numbers are read
//! as bytes by the narrow scanner. Formats, arguments and destinations are the
//! caller's obligation.
#![allow(
    clippy::collapsible_if,
    clippy::manual_range_contains,
    clippy::question_mark
)] // as the verifier reads them
use super::super::caller::{Cells, Room, Text, copy, head, put};
#[cfg(verus_keep_ghost)]
use super::super::caller::{holds, width};
use super::super::format_grammar::{BIG_L, H, HH, L, PLAIN};
use super::super::sink::Array;
#[cfg(verus_keep_ghost)]
use super::arguments::{LONG_DOUBLE, fits, fits_pointer, fits_wide, units};
use super::wide_print::Source;
use super::{
    Args, VaList,
    arguments::{promised, text_promised},
    c_void, save_count,
};
use core::ptr::null_mut;
use vstd::prelude::*;
const ENOMEM: i32 = 12;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn fwide(p: *const c_void, mode: i32) -> i32;
    fn __fgetwc_unlocked(p: *const c_void) -> u32;
    fn ungetwc(c: u32, p: *const c_void) -> u32;
    fn __velc_wscan_unget(c: i32, p: *const c_void);
    fn iswspace(c: u32) -> i32;
    fn wctomb(out: *mut u8, c: i32) -> i32;
    static stdin: *const c_void;
    fn __velc_scan_wide_number(
        f: *const c_void,
        width: usize,
        t: u8,
        size: u8,
        dst: *mut u8,
        count: *mut usize,
    ) -> i32;
}
verus! {
const WEOF:u32=u32::MAX;
/// Append a digit to a field width, which stops at the largest int.
fn width_digit(w:usize,d:u8)->(r:usize)
    requires w<=i32::MAX,d<=9
    ensures r<=i32::MAX,
      r==if w*10+d<=i32::MAX{w*10+d}else{i32::MAX as int}
{
    let x=w as u64*10+d as u64;
    if x<=i32::MAX as u64{x as usize}else{i32::MAX as usize}
}
/// Whether `lo-hi` names `c`: the upper end does even if the range is empty.
fn set_contains(lo:u32,hi:u32,c:u32)->(r:bool)
    ensures r==(lo<=c<=hi || c==hi)
{lo<=c&&c<=hi||c==hi}
fn disposition(matches:i32,input_failure:bool)->(r:i32)
    ensures r==if matches==0&&input_failure{-1i32}else{matches}
{if matches==0&&input_failure{-1}else{matches}}
/// The length of a printf that stores as many bytes for `%n`: none for `L`.
fn count_length(size:u8)->(r:u8)
    ensures r==if size==1{HH}else if size==2{H}else if size==0{PLAIN}else if size==5{BIG_L}else{L}
{if size==1 {HH} else if size==2 {H} else if size==0 {PLAIN} else if size==5 {BIG_L} else {L}}
/// The same for a number: a pointer has the size of a long, and `L` names a long double.
/// The scanner of numbers asks for one also at a conversion for which C does not define `L`.
spec fn number_length(code:u8,size:u8)->u8 {
    if code==b'p' {L} else if size==1 {HH} else if size==2 {H} else if size==0 {PLAIN} else if size==5 {LONG_DOUBLE} else {L}
}
/// The bytes of `n` units.
fn text_extent(n:usize,wide:bool)->(r:Option<usize>)
    ensures
        r.is_some() <==> n>0 && n*(if wide {4int} else {1})<=isize::MAX,
        r matches Some(b) ==> b==n*(if wide {4int} else {1}),
{
    let max=isize::MAX as usize;
    if n==0 || n>max {return None;}
    if wide {
        if n>max/4 {None} else {Some(n*4)}
    } else {Some(n)}
}
fn text_growth(cap:usize,need:usize)->(r:usize)
    requires cap<=isize::MAX,need<=isize::MAX,
    ensures
        r>=cap,r>=need,r<=isize::MAX,
        need>cap && 2*cap+1>=need && 2*cap+1<=isize::MAX ==> r==2*cap+1,
{
    if need<=cap {cap}
    else if cap<=(isize::MAX as usize-1)/2 && 2*cap+1>=need {2*cap+1}
    else {need}
}
/// Units of new storage: one more than a counted item, or 31.
fn text_room(counted:bool,limit:usize)->(r:usize)
 requires limit<=i32::MAX
 ensures r==if counted{limit+1}else{31int}
{if counted{limit+1}else{31}}
/// Whether narrow storage grows after a character: once another one of four
/// bytes would not fit. The first two sizes, below four, are exact.
fn text_low(cap:usize,used:usize)->(r:bool)
 ensures r==(cap>=4 && used+4>cap)
{cap>=4 && used>cap-4}

/// `iswspace`.
#[verifier::external_body]
#[inline(always)]
fn space(c:u32)->bool {
    // SAFETY: a function of the locale without a pointer.
    unsafe{iswspace(c)!=0}
}
/// `wctomb`: the bytes of a character, or a negative number.
#[verifier::external_body]
#[inline(always)]
fn encode(to:&mut [u8;4],c:u32)->i32 {
    // SAFETY: no character has more bytes than this array.
    unsafe{wctomb(to.as_mut_ptr(),c as i32)}
}
#[verifier::external_body]
fn no_memory() {super::super::streams::errno(ENOMEM);}

impl<'a> Source<'a> {
    fn accept(&mut self,c:u8)->(r:bool)
        ensures final(self).left()<=old(self).left(),r ==> final(self).left()<old(self).left(),
    {
        let yes=self.peek()==c as i32 && c!=0;
        if yes {self.advance();}
        yes
    }
    fn digit(&self)->(r:Option<u8>)
        ensures r matches Some(d) ==> d<=9 && self.left()>0,
    {
        let c=self.peek();
        if 48<=c && c<=57 {Some((c-48) as u8)} else {None}
    }
}
struct Spec {
    /// An argument by number, counted from the next one, which stays next.
    position:Option<u8>,
    discard:bool,
    width:usize,
    allocate:bool,
    size:u8, // 0 plain, 1 hh, 2 h, 3 l/z/t, 4 ll/j, 5 L
    code:u8,
}
impl Spec {
    fn parse(f:&mut Source<'_>)->(r:Option<Self>)
        ensures
            final(f).left()<=old(f).left(),
            r matches Some(s) ==> s.width<=i32::MAX && (s.position matches Some(d) ==> d<=9),
    {
        let discard=f.accept(b'*');
        let mut position=None;
        if !discard {
            if let Some(d)=f.digit() {
                let mut probe=f.again();
                probe.advance();
                if probe.accept(b'$') {
                    position=Some(d);
                    *f=probe;
                }
            }
        }
        let mut width=0;
        while let Some(d)=f.digit()
            invariant width<=i32::MAX,f.left()<=old(f).left(),
            decreases f.left(),
        {
            width=width_digit(width,d);
            f.advance();
        }
        let allocate=f.accept(b'm');
        let mut size=if f.accept(b'h') {
            if f.accept(b'h') {1} else {2}
        } else if f.accept(b'l') {
            if f.accept(b'l') {4} else {3}
        } else if f.accept(b'j') {
            4
        } else if f.accept(b'z') || f.accept(b't') {
            3
        } else if f.accept(b'L') {
            5
        } else {
            0
        };
        // Zero, a character without a conversion, fails later than this if a
        // length is in front of it.
        let c=f.advance();
        let mut code=if 0<=c && c<=255 {c as u8} else {0};
        if code==b'S' || code==b'C' {
            code=if code==b'S' {b's'} else {b'c'};
            size=3;
        }
        if !matches!(code,b'd'|b'i'|b'o'|b'u'|b'x'|b'X'|b'p'|b'n'|b's'|b'c'|b'['
            |b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G') {
            if size==0 {return None;}
            code=0;
        }
        Some(Self{position,discard,width,allocate,size,code})
    }
}
impl<'a> Set<'a> {
    /// Take the text of a set, whose first character never ends it.
    fn parse(f:&mut Source<'a>)->(r:Option<Self>)
        ensures final(f).left()<=old(f).left(),
    {
        let invert=f.accept(b'^');
        let set=Self::Listed(f.again(),invert);
        f.accept(b']');
        loop
            invariant f.left()<=old(f).left(),
            decreases f.left(),
        {
            let c=f.advance();
            if c==0 {return None;}
            if c==93 {return Some(set);}
        }
    }
    fn contains(&self,c:u32)->bool {
        let (mut f,invert)=match self {
            Set::All=>return true,
            Set::Solid=>return !space(c),
            Set::Listed(f,invert)=>(f.again(),*invert),
        };
        let mut before=f.advance() as u32;
        let mut found=before==c;
        while !found && f.peek()!=93 && f.peek()!=0
            decreases f.left(),
        {
            let low=before;
            before=f.advance() as u32;
            found=if before==45 && f.peek()!=93 {
                before=f.advance() as u32;
                set_contains(low,before,c)
            } else {
                before==c
            };
        }
        found!=invert
    }
}
/// The stream, which this thread has.
#[verifier::external_body]
struct Input(*const c_void);
impl Input {
    /// # Safety
    /// A live stream, exclusive under B8/B13. Only this makes an `Input`.
    #[verifier::external_body]
    #[inline(always)]
    unsafe fn new(f:*const u8)->Input {Input(f.cast())}
    #[verifier::external_body]
    #[inline(always)]
    fn get(&self)->u32 {
        // SAFETY: a live stream.
        unsafe{__fgetwc_unlocked(self.0)}
    }
    /// Return the character of the last `get`. For ASCII musl moves its cursor
    /// back, which keeps the status of the stream.
    fn unget(&self,c:u32) {
        if c<128 {self.back_byte(c as i32);}
        else if c!=WEOF {self.back_wide(c);}
    }
    #[verifier::external_body]
    #[inline(always)]
    fn back_byte(&self,c:i32) {
        // SAFETY: a live stream.
        unsafe{__velc_wscan_unget(c,self.0);}
    }
    #[verifier::external_body]
    #[inline(always)]
    fn back_wide(&self,c:u32) {
        // SAFETY: a live stream.
        unsafe{ungetwc(c,self.0);}
    }
    /// A number, which goes to `dst` unless that is null.
    ///
    /// # Safety
    /// `dst` is null or the object that the conversion names, and nobody else uses it.
    #[verifier::external_body]
    unsafe fn number(&self,spec:&Spec,dst:*mut u8,count:&mut usize)->i32
        requires dst@.addr==0 || fits(dst as *const u8,number_length(spec.code,spec.size)),
    {
        // SAFETY: the promise about `dst`, and a live stream.
        unsafe{__velc_scan_wide_number(self.0,spec.width,spec.code,spec.size,dst,count)}
    }
    /// Skip blanks, counting them. Returns the next character, already taken.
    #[verifier::exec_allows_no_decreases_clause]
    fn solid(&self,read:&mut usize)->u32 {
        loop {
            let c=self.get();
            if !space(c) {return c;}
            *read=read.wrapping_add(1);
        }
    }
}

/// The right to storage of the C allocator.
#[verifier::external_body]
tracked struct Block {}
impl Block {
    uninterp spec fn at(self)->*mut u8;
    /// The bytes of the block.
    uninterp spec fn size(self)->int;
}
#[allow(dead_code)] // Only the proof reads the fields.
tracked struct Own<T> {cells:Cells<T>,block:Block}
impl<T> Own<T> {
    /// This is storage at `at` for `n` elements, with the right to each of them.
    spec fn is(self,at:*mut T,n:int)->bool {
        self.block.at()==at as *mut u8 && self.block.size()==n*width::<T>() && holds(self.cells,at,n)
    }
}
/// Storage for `n` elements instead of that for `cap`. Its elements stay as they are.
/// No change if there is no memory.
#[verifier::external_body]
#[inline(always)]
fn enlarge<T>(at:&mut *mut T,cap:&mut usize,n:usize,bytes:usize,Tracked(own):Tracked<&mut Option<Own<T>>>)->(r:bool)
    requires
        0<n,bytes==n*width::<T>(),*old(cap)<n,vstd::layout::align_of::<T>()<=16,
        *old(cap)==0 ==> old(at)@.addr==0,
        *old(cap)!=0 ==> *old(own) is Some && old(own)->0.is(*old(at),*old(cap) as int),
    ensures
        !r ==> *final(own)==*old(own) && *final(at)==*old(at) && *final(cap)==*old(cap),
        r ==> *final(cap)==n && final(at)@.addr!=0 && *final(own) is Some && final(own)->0.is(*final(at),n as int),
    opens_invariants none
    no_unwind
{
    // SAFETY: null, or a block of the allocator that goes away.
    let new=unsafe{if at.is_null() {malloc(bytes)} else {realloc(at.cast(),bytes)}};
    if new.is_null() {return false;}
    *at=new.cast();
    *cap=n;
    true
}
/// Give storage back.
#[verifier::external_body]
#[inline(always)]
fn give_back<T>(at:*mut T,cap:&mut usize,Tracked(own):Tracked<&mut Option<Own<T>>>)
    requires *old(cap)!=0,*old(own) is Some,old(own)->0.is(at,*old(cap) as int),
    ensures *final(cap)==0,*final(own) is None,
    opens_invariants none
    no_unwind
{
    *cap=0;
    // SAFETY: a block of the allocator that nobody uses any more.
    unsafe{free(at.cast())}
}
/// Storage of `cap` elements, which is freed unless it is published.
#[allow(dead_code)] // Only the proof reads one of the fields.
struct Stock<T> {
    at:*mut T,
    cap:usize,
    own:Tracked<Option<Own<T>>>,
}
impl<T> Stock<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.cap<=isize::MAX
        &&& self.cap==0 ==> self.at@.addr==0
        &&& self.cap!=0 ==> self.own@ is Some && self.own@->0.is(self.at,self.cap as int)
    }
    fn new()->(r:Self)
        ensures r.cap==0,
    {Self{at:null_mut(),cap:0,own:Tracked(None)}}
    /// Room for `need` elements at least.
    fn reserve(&mut self,need:usize)->(r:Result<(),Fail>)
        requires width::<T>()==1 || width::<T>()==4,vstd::layout::align_of::<T>()<=16,
        ensures final(self).cap>=old(self).cap,r.is_ok() ==> final(self).cap>=need,
    {
        proof {use_type_invariant(&*self);}
        if need<=self.cap {return Ok(());}
        if need>isize::MAX as usize {
            no_memory();
            return Err(Fail::Input);
        }
        let cap=text_growth(self.cap,need);
        let bytes=match text_extent(cap,size_of::<T>()==4) {
            Some(n)=>n,
            None=>{
                no_memory();
                return Err(Fail::Input);
            }
        };
        if enlarge(&mut self.at,&mut self.cap,cap,bytes,Tracked(self.own.borrow_mut())) {Ok(())}
        else {Err(Fail::Input)}
    }
    /// The storage, which is the program's from now on.
    fn publish(&mut self)->*mut T {
        let at=self.at;
        clear(&mut self.at,&mut self.cap);
        at
    }
}
impl Stock<u8> {
    fn write(&mut self,k:usize,from:&[u8])
        requires k+from.len()<=old(self).cap,
        ensures final(self).cap==old(self).cap,
    {
        proof {use_type_invariant(&*self);}
        if from.len()==0 {return;}
        copy_own(self.at,k,from,Ghost(self.cap as int),Tracked(self.own.borrow_mut()));
    }
}
impl Stock<i32> {
    fn put(&mut self,k:usize,v:i32)
        requires k<old(self).cap,
        ensures final(self).cap==old(self).cap,
    {
        proof {use_type_invariant(&*self);}
        put_own(self.at,k,v,Ghost(self.cap as int),Tracked(self.own.borrow_mut()));
    }
}
#[inline(always)]
fn copy_own(at:*mut u8,k:usize,from:&[u8],Ghost(cap):Ghost<int>,Tracked(own):Tracked<&mut Option<Own<u8>>>)
    requires k+from.len()<=cap,*old(own) is Some,old(own)->0.is(at,cap),
    ensures *final(own) is Some,final(own)->0.is(at,cap),
    opens_invariants none
    no_unwind
{
    let tracked own=own.tracked_borrow_mut();
    copy(from,at,k,Ghost(cap),Tracked(&mut own.cells));
}
#[inline(always)]
fn put_own<T>(at:*mut T,k:usize,v:T,Ghost(cap):Ghost<int>,Tracked(own):Tracked<&mut Option<Own<T>>>)
    requires k<cap,*old(own) is Some,old(own)->0.is(at,cap),
    ensures *final(own) is Some,final(own)->0.is(at,cap),
    opens_invariants none
    no_unwind
{
    let tracked own=own.tracked_borrow_mut();
    put(at,k,v,Ghost(cap),Tracked(&mut own.cells));
}
#[inline(always)]
fn clear<T>(at:&mut *mut T,cap:&mut usize)
    ensures final(at)@.addr==0,*final(cap)==0,
    opens_invariants none
    no_unwind
{
    *at=null_mut();
    *cap=0;
}
impl<T> Drop for Stock<T> {
    #[inline(always)]
    fn drop(&mut self)
        opens_invariants none
        no_unwind
    {
        proof {use_type_invariant(&*self);}
        if self.cap!=0 {
            let at=self.at;
            release(&mut self.at,&mut self.cap,at,Tracked(self.own.borrow_mut()));
        }
    }
}
#[inline(always)]
fn release<T>(place:&mut *mut T,cap:&mut usize,at:*mut T,Tracked(own):Tracked<&mut Option<Own<T>>>)
    requires *old(cap)!=0,*old(own) is Some,old(own)->0.is(at,*old(cap) as int),
    ensures final(place)@.addr==0,*final(cap)==0,
    opens_invariants none
    no_unwind
{
    give_back(at,cap,Tracked(own));
    *place=null_mut();
}

impl<'a> Place<'a> {
    /// `n` units are there.
    spec fn has(self,n:int)->bool {
        match self {
            Place::Nowhere=>true,
            Place::Bytes(a)=>a.all().len()==n && a.most()==usize::MAX,
            Place::Wide(a)=>a.all().len()==n && a.most()==usize::MAX,
            Place::OwnBytes(s)=>n<=s.cap,
            Place::OwnWide(s)=>n<s.cap,
        }
    }
    /// Stores a character behind `used` units. One without an encoding fails even if
    /// nothing is stored.
    fn push(&mut self,used:&mut usize,c:u32,wide:bool)->(r:Result<(),Fail>)
        requires old(self).has(*old(used) as int),
        ensures r.is_ok() ==> final(self).has(*final(used) as int),
    {
        broadcast use vstd::layout::layout_of_primitives;
        proof {units();}
        let k= *used;
        // No object is that large.
        if k>=isize::MAX as usize-4 {return Err(Fail::Input);}
        if wide {
            match self {
                Place::Wide(a)=>{
                    a.push(k,c as i32);
                    *used=k+1;
                }
                Place::OwnWide(s)=>{
                    s.put(k,c as i32);
                    *used=k+1;
                    if k+1==s.cap {s.reserve(k+2)?;}
                }
                _=>{}
            }
            return Ok(());
        }
        let mut text=[0u8;4];
        let n=encode(&mut text,c);
        if n<0 {return Err(Fail::Input);}
        let n=if n<4 {n as usize} else {4};
        match self {
            Place::Bytes(a)=>{
                a.store(k,head(&text,n));
                *used=k+n;
            }
            Place::OwnBytes(s)=>{
                // musl writes past the end of storage below four bytes.
                s.reserve(k+n)?;
                s.write(k,head(&text,n));
                *used=k+n;
                if text_low(s.cap,k+n) {
                    let more=s.cap.wrapping_add(1);
                    s.reserve(more)?;
                }
            }
            _=>{}
        }
        Ok(())
    }
    /// Stores the zero behind `used` units.
    fn end(&mut self,used:usize)->(r:Result<(),Fail>)
        requires old(self).has(used as int),used<isize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        proof {units();}
        match self {
            Place::Nowhere=>{}
            Place::Bytes(a)=>{a.push(used,0);}
            Place::Wide(a)=>{a.push(used,0);}
            Place::OwnBytes(s)=>{
                s.reserve(used+1)?;
                s.write(used,&[0]);
            }
            Place::OwnWide(s)=>{s.put(used,0);}
        }
        Ok(())
    }
}
// The verifier adds an impl to each enum. Behind the others it changes no symbol.
/// Why a scan stops: only the first one can make the result -1.
enum Fail {
    Input,
    Match,
}
/// What a text item admits.
enum Set<'a> {
    All,
    Solid,
    /// The text of a set, and whether it is inverted.
    Listed(Source<'a>,bool),
}
/// Where the units of an item go: nowhere, to the array of the C caller, or to
/// storage.
enum Place<'a> {
    Nowhere,
    Bytes(Array<'a,u8>),
    Wide(Array<'a,i32>),
    OwnBytes(Stock<u8>),
    OwnWide(Stock<i32>),
}
/// Reads an item. `dst` is null, an array, or for `m` a slot for the storage.
///
/// # Safety
/// `dst` is as said, big enough for the item, and nobody else uses it.
#[verifier::exec_allows_no_decreases_clause]
unsafe fn text(f:&Input,spec:&Spec,set:&Set<'_>,dst:*mut u8)->Result<usize,Fail>
    requires spec.width<=i32::MAX,
{
    broadcast use vstd::layout::layout_of_primitives;
    proof {units();}
    let single=spec.code==b'c';
    let limit=if single && spec.width==0 {1} else {spec.width};
    let allocate=spec.allocate && dst.addr()!=0;
    let wide=spec.size==3;
    let mut place=if allocate {
        let room=text_room(single,limit);
        if wide {
            let mut s=Stock::<i32>::new();
            s.reserve(room)?;
            Place::OwnWide(s)
        } else {
            let mut s=Stock::<u8>::new();
            s.reserve(room)?;
            Place::OwnBytes(s)
        }
    } else if dst.addr()==0 || spec.size!=0 && !wide {
        Place::Nowhere
    } else if wide {
        unsafe{promised(dst as *const u8,Ghost(PLAIN))};
        proof {fits_wide(dst as *const u8);}
        Place::Wide(unsafe{Array::new(dst as *mut i32,usize::MAX)})
    } else {
        unsafe{text_promised(dst,Ghost(1))};
        Place::Bytes(unsafe{Array::new(dst,usize::MAX)})
    };
    let mut used=0;
    let mut count=0usize;
    while limit==0 || count<limit
        invariant place.has(used as int),
    {
        let c=f.get();
        if c==WEOF || !set.contains(c) {
            f.unget(c);
            if single || count==0 {return Err(Fail::Match);}
            break;
        }
        place.push(&mut used,c,wide)?;
        count=count.wrapping_add(1);
    }
    if !single {
        if used>=isize::MAX as usize {return Err(Fail::Input);}
        place.end(used)?;
    }
    if allocate {
        let at=match &mut place {
            Place::OwnBytes(s)=>s.publish(),
            Place::OwnWide(s)=>s.publish() as *mut u8,
            _=>null_mut(),
        };
        // The format asks for a pointer to a pointer.
        unsafe{promised(dst as *const u8,Ghost(L))};
        proof {fits_pointer(dst as *const u8);}
        let mut slot=unsafe{Room::new(dst as *mut *mut u8,1)};
        slot.set(0,at);
    }
    Ok(count)
}

/// Follows a format, and counts the items that were stored.
///
/// # Safety
/// The arguments are of the kinds that the format names, and each of them is null or
/// an object that it asks for.
unsafe fn run(f:&Input,mut fmt:Source<'_>,args:&mut Args,matches:&mut i32)->Result<(),Fail> {
    let mut read=0;
    loop
        decreases fmt.left(),
    {
        let ghost left=fmt.left();
        let ch=fmt.advance();
        if ch==0 {return Ok(());}
        if space(ch as u32) {
            while fmt.peek()!=0 && space(fmt.peek() as u32)
                invariant fmt.left()<left,
                decreases fmt.left(),
            {
                fmt.advance();
            }
            let c=f.solid(&mut read);
            f.unget(c);
            continue;
        }
        let double=fmt.peek()==37;
        if ch!=37 || double {
            let c=if ch==37 {
                fmt.advance();
                f.solid(&mut read)
            } else {
                f.get()
            };
            if c!=ch as u32 {
                f.unget(c);
                return Err(if c==WEOF {Fail::Input} else {Fail::Match});
            }
            read=read.wrapping_add(1);
            continue;
        }
        let Some(spec)=Spec::parse(&mut fmt) else {return Err(Fail::Input);};
        // The format promises these pointer arguments.
        let dst=if spec.discard {
            null_mut()
        } else {
            let next=match spec.position {
                Some(d)=>unsafe{args.distant(d)},
                None=>unsafe{args.pointer()},
            };
            match next {Ok(p)=>p as *mut u8,Err(_)=>return Err(Fail::Input)}
        };
        if spec.code==b'n' {
            if dst.addr()!=0 {
                // The length is one that `save_count` has.
                let _=unsafe{save_count(dst as *const u8,count_length(spec.size),read)};
            }
            continue;
        }
        let c=if spec.code==b'c' || spec.code==b'[' {f.get()} else {f.solid(&mut read)};
        if c==WEOF {return Err(Fail::Input);}
        f.unget(c);
        let set=match spec.code {
            0=>return Err(Fail::Input),
            b'c'=>Some(Set::All),
            b's'=>Some(Set::Solid),
            b'['=>match Set::parse(&mut fmt) {
                Some(set)=>Some(set),
                None=>return Err(Fail::Input),
            },
            _=>None,
        };
        let n=if let Some(set)=set {
            unsafe{text(f,&spec,&set,dst)}?
        } else {
            let mut count=0;
            // The object that the conversion names, unless there is none.
            unsafe{promised(dst as *const u8,Ghost(if dst@.addr==0 {BIG_L} else {number_length(spec.code,spec.size)}))};
            match unsafe{f.number(&spec,dst,&mut count)} {
                1=>count,
                0=>return Err(Fail::Match),
                _=>return Err(Fail::Input),
            }
        };
        read=read.wrapping_add(n);
        if dst.addr()!=0 {*matches=(*matches).wrapping_add(1);}
    }
}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vfwscanf(f: *const c_void, fmt: *const i32, args: *const VaList) -> i32 {
    // SAFETY: the caller gives a live stream; the guard keeps it exclusive under B8/B13.
    let _locked = unsafe { crate::streams::locked(f) };
    unsafe { fwide(f, 1) };
    let mut matches = 0;
    // SAFETY: the C caller gives a live stream, a format that ends, and the arguments
    // that it names.
    let end = unsafe {
        run(
            &Input::new(f.cast()),
            Source(Text::wide(fmt)),
            &mut Args::new(args),
            &mut matches,
        )
    };
    disposition(matches, matches!(end, Err(Fail::Input)))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vwscanf(fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { vfwscanf(stdin, fmt, args) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vswscanf(src: *const i32, fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { crate::streams::with_scan_source(src, |f| vfwscanf(f, fmt, args)) }
}
