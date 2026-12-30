#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Cells, Text, at, at_mut, filled};
use core::{
    ffi::{CStr, c_char, c_void},
    mem, ptr,
};
use errno::set_errno;
use velc_base::caller;
use velc_base::errno;
use velc_lock::alone::Raw;
use velc_lock::locked::{Locked, Rule};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_ref},
};
verus! {
#[repr(C)]
pub struct Mnt {
    fs: Raw<c_char>,
    dir: Raw<c_char>,
    kind: Raw<c_char>,
    opts: Raw<c_char>,
    freq: i32,
    pass: i32,
}
}
const _: () = assert!(
    size_of::<Mnt>() == 40
        && align_of::<Mnt>() == 8
        && core::mem::offset_of!(Mnt, opts) == 24
        && core::mem::offset_of!(Mnt, freq) == 32
);
unsafe extern "C" {
    fn free(p: *mut c_void);
    fn strchr(p: *const c_char, c: i32) -> *mut c_char;
    fn fopen(p: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fclose(f: *mut c_void) -> i32;
    fn fgets(p: *mut c_char, n: i32, f: *mut c_void) -> *mut c_char;
    fn ferror(f: *mut c_void) -> i32;
    fn feof(f: *mut c_void) -> i32;
    fn getline(p: *mut *mut c_char, n: *mut usize, f: *mut c_void) -> isize;
    fn fscanf(f: *mut c_void, fmt: *const c_char, ...) -> i32;
    fn sscanf(p: *const c_char, fmt: *const c_char, ...) -> i32;
    fn fprintf(f: *mut c_void, fmt: *const c_char, ...) -> i32;
    fn fseek(f: *mut c_void, pos: i64, w: i32) -> i32;
}
verus! {
#[allow(clippy::manual_range_contains)]
fn space(c:u8)->(r:bool)
 ensures r==(c==32 || 9<=c<=13)
{c==32 || (9<=c && c<=13)}
fn stop(c:u8)->(r:bool)
 ensures r==(c==32 || c==9 || c==10)
{c==32||c==9||c==10}
spec fn blank(c:u8)->bool {c==32 || 9<=c<=13}
spec fn separator(c:u8)->bool {c==32 || c==9 || c==10}
spec fn window(b:Seq<u8>,i:int,start:int,end:int)->bool {
 &&& i<=start<=end<=b.len()
 &&& forall|j:int| i<=j<start ==> blank(#[trigger] b[j])
 &&& start<b.len() ==> !blank(b[start])
 &&& forall|j:int| start<=j<end ==> !separator(#[trigger] b[j])
 &&& end<b.len() ==> separator(b[end])
}
fn token(b:&[u8],i:usize)->(r:(usize,usize))
 requires i<=b.len()
 ensures window(b@,i as int,r.0 as int,r.1 as int)
{
 let mut start=i;
 while start<b.len()
 invariant i<=start<=b.len(), forall|j:int| i<=j<start ==> blank(#[trigger] b@[j])
 ensures start<b.len() ==> !blank(b@[start as int])
 decreases b.len()-start
 {
  let Some(c)=b.get(start).copied()else{break;};
  if !space(c){break;}
  start+=1;
 }
 let mut end=start;
 while end<b.len()
 invariant start<=end<=b.len(), forall|j:int| start<=j<end ==> !separator(#[trigger] b@[j])
 ensures end<b.len() ==> separator(b@[end as int])
 decreases b.len()-end
 {
  let Some(c)=b.get(end).copied()else{break;};
  if stop(c){break;}
  end+=1;
 }
 (start,end)
}
fn fields(b:&[u8])->(r:[usize;8])
 ensures 0<=r[0]<=r[1]<=r[2]<=r[3]<=r[4]<=r[5]<=r[6]<=r[7]<=b.len(),
 window(b@,0,r[0] as int,r[1] as int), window(b@,r[1] as int,r[2] as int,r[3] as int),
 window(b@,r[3] as int,r[4] as int,r[5] as int), window(b@,r[5] as int,r[6] as int,r[7] as int)
{
 let (a,b1)=token(b,0);let (c,d)=token(b,b1);let (e,f)=token(b,d);let (g,h)=token(b,f);
 [a,b1,c,d,e,f,g,h]
}
#[allow(clippy::manual_range_contains)]
fn octal(c:u8)->(v:Option<u16>)
 ensures v==if 48<=c<=55{Some(((c as int)-48) as u16)}else{None}
{if 48<=c && c<=55{Some((c as u16)-48)}else{None}}
fn oct_step(v:u16,n:u16)->(r:u16)
 requires v<=255,n<=7
 ensures r==(v*8+n)%256,r<=255
{(v*8+n)%256}
spec fn od(c:u8)->bool {48<=c<=55}
spec fn decoded(v:[u8;4],n:usize)->(int,usize){
 if v[0]!=92 || n==1{(v[0] as int,1usize)}
 else if v[1]==92{(92int,2usize)}
 else if !od(v[1]){(92int,1usize)}
 else {
   let a=v[1] as int-48;
   let b=(a*8+v[2] as int-48)%256;
   let c=(b*8+v[3] as int-48)%256;
   let p=if n>=3 && od(v[2]) {if n==4 && od(v[3]){(c,4usize)}else{(b,3usize)}}else{(a,2usize)};
   if p.0==0{(92int,1usize)}else{p}
 }
}
#[allow(clippy::collapsible_if)]
fn escaped(v:[u8;4],n:usize)->(r:(u8,usize))
 requires 1<=n<=4
 ensures 1<=r.1<=n, (r.0 as int,r.1)==decoded(v,n),
 v[0]!=92 ==> r==(v[0],1usize),
 v[0]==92 && n>=2 && v[1]==92 ==> r==(92u8,2usize),
 r.1>1 && !(n>=2 && v[1]==92) ==> r.0!=0
{
 if v[0]!=92 || n==1{return(v[0],1);}
 if v[1]==92{return(92,2);}
 let Some(a)=octal(v[1])else{return(92,1);};
 let mut value=a;let mut width=2usize;
 if n>=3 {
  if let Some(b)=octal(v[2]){
   value=oct_step(value,b);width=3;
   if n==4{
    if let Some(c)=octal(v[3]){value=oct_step(value,c);width=4;}
   }
  }
 }
 if value==0{(92,1)}else{(value as u8,width)}
}
fn advance(i:usize,j:usize,t:usize,_n:usize)->(r:(usize,usize))
 requires j<=i<_n,1<=t<=_n-i
 ensures r.0 as int==i as int+t as int,r.1 as int==j as int+1,r.1<=r.0<=_n
{(i+t,j+1)}
/// Decodes the escapes from `from` to `to` in their place, and ends the field.
fn unescape(line:&mut [u8],from:usize,to:usize)
 requires from<=to<old(line).len()
 ensures final(line).len()==old(line).len(),
 forall|k:int| 0<=k<from || to<k<old(line).len() ==> #[trigger] final(line)@[k]==old(line)@[k],
 exists|k:int| from<=k<=to && #[trigger] final(line)@[k]==0
{
 let mut i=from;let mut j=from;
 while i<to
 invariant from<=j<=i<=to<line.len(),line.len()==old(line).len(),
 forall|k:int| 0<=k<from || to<k<line.len() ==> #[trigger] line@[k]==old(line)@[k]
 decreases to-i
 {
  let n=if to-i<4{to-i}else{4};
  let mut src=[*at(line,i),0,0,0];
  if n>1{src[1]= *at(line,i+1);}
  if n>2{src[2]= *at(line,i+2);}
  if n>3{src[3]= *at(line,i+3);}
  let (value,take)=escaped(src,n);
  *at_mut(line,j)=value;
  let next=advance(i,j,take,to);
  i=next.0;j=next.1;
 }
 *at_mut(line,j)=0;
 assert(line@[j as int]==0);
}
/// Ends the four fields, and decodes each.
fn separate(line:&mut [u8],f:[usize;8])
 requires f[0]<=f[1]<=f[2]<=f[3]<=f[4]<=f[5]<=f[6]<=f[7]<old(line).len()
 ensures final(line).len()==old(line).len()
{
 *at_mut(line,f[1])=0;
 *at_mut(line,f[3])=0;
 *at_mut(line,f[5])=0;
 *at_mut(line,f[7])=0;
 unescape(line,f[0],f[1]);
 unescape(line,f[2],f[3]);
 unescape(line,f[4],f[5]);
 unescape(line,f[6],f[7]);
}
fn option_delim(c:u8)->(r:bool)
 ensures r==(c==0 || c==44 || c==61)
{c==0 || c==44 || c==61}
#[inline(always)]
pub open spec fn matches_key(s:Seq<u8>,key:Seq<u8>,i:int)->bool {
 &&& 0<=i && i+key.len()<=s.len()
 &&& forall|j:int| 0<=j<key.len() ==> #[trigger] key[j]==s[i+j]
}
#[inline(always)]
pub open spec fn option_at(s:Seq<u8>,key:Seq<u8>,i:int)->bool {
 let end=i+key.len();
 &&& matches_key(s,key,i)
 &&& i==0 || s[i-1]==44
 &&& end==s.len() || s[end]==44 || s[end]==61
}
fn prefix(s:&Text<'_,u8>,key:&Text<'_,u8>,i:usize,n:usize,k:usize)->(r:bool)
 requires i<=n==s.rest().len(), k==key.rest().len(),
 ensures r <==> matches_key(s.rest(),key.rest(),i as int)
{
 if k>n-i{return false;}
 let mut j=0usize;
 while j<k
 invariant j<=k==key.rest().len(),i+k<=n==s.rest().len(),
 forall|a:int| 0<=a<j ==> #[trigger] key.rest()[a]==s.rest()[i as int+a]
 decreases k-j
 {
  if key.char_at(j)!=s.char_at(i+j){
   assert(key.rest()[j as int]!=s.rest()[i as int+j]);
   return false;
  }
  j+=1;
 }
 true
}
fn locate(s:&Text<'_,u8>,key:&Text<'_,u8>)->(r:Option<usize>)
 ensures r is Some ==> option_at(s.rest(),key.rest(),r->0 as int),
 forall|a:int| #[trigger] option_at(s.rest(),key.rest(),a) ==> r is Some && r->0<=a
{
 let n=s.byte_len();
 let k=key.byte_len();
 let mut i=0usize;
 let mut candidate=true;
 loop
 invariant i<=n==s.rest().len(),k==key.rest().len(),candidate == (i==0 || s.rest()[i as int-1]==44),
 forall|a:int| #[trigger] option_at(s.rest(),key.rest(),a) ==> i<=a
 decreases n-i
 {
  if candidate && prefix(s,key,i,n,k){
   let c=if i+k==n {0} else {s.char_at(i+k)};
   if option_delim(c){return Some(i);}
  }
  assert(!option_at(s.rest(),key.rest(),i as int));
  if i==n{return None;}
  candidate=s.char_at(i)==44;
  i+=1;
 }
}
}
verus! {
/// What `getline` keeps: a block of `room` bytes, or none.
struct Line {
    text: Raw<c_char>,
    room: usize,
}
/// What `getmntent` uses again in each call.
struct Scratch {
    line: Line,
    one: Mnt,
}
impl Rule for Scratch {
    #[inline(always)]
    closed spec fn good(self) -> bool { true }
}
}
const NONE: Raw<c_char> = Raw(ptr::null_mut());
const NO_LINE: Line = Line {
    text: NONE,
    room: 0,
};
const NO_ENTRY: Mnt = Mnt {
    fs: NONE,
    dir: NONE,
    kind: NONE,
    opts: NONE,
    freq: 0,
    pass: 0,
};
/// The lock is held only for a moment and never while a stream is read, which may
/// block, and may call the program, which may call `getmntent` or `fork`.
static SCRATCH: Locked<Scratch> = Locked::new(Scratch {
    line: NO_LINE,
    one: NO_ENTRY,
});
#[unsafe(no_mangle)]
extern "C" fn __velc_mntent_fork_gate(phase: i32) {
    if phase < 0 {
        SCRATCH.close();
    } else {
        // SAFETY: fork calls this in pairs.
        unsafe { SCRATCH.reopen() };
    }
}
core::arch::global_asm!(".hidden __velc_mntent_fork_gate");
fn parse(
    f: *mut c_void,
    m: *mut Mnt,
    mut line: *mut c_char,
    n: i32,
    mut own: Option<(&mut Raw<c_char>, &mut usize)>,
) -> *mut Mnt {
    unsafe {
        (&raw mut (*m).freq).write(0);
        (&raw mut (*m).pass).write(0);
    }
    if own.is_none() && n <= 0 {
        set_errno(34);
        return ptr::null_mut();
    }
    loop {
        let read_ok = if let Some((kept, room)) = &mut own {
            let ok = unsafe { getline(&raw mut kept.0, &raw mut **room, f) } >= 0;
            line = kept.0;
            ok
        } else {
            !unsafe { fgets(line, n, f) }.is_null()
        };
        if !read_ok || unsafe { feof(f) != 0 || ferror(f) != 0 } {
            return ptr::null_mut();
        }
        let bytes = unsafe { CStr::from_ptr(line) }.to_bytes();
        if unsafe { strchr(line, 10) }.is_null() {
            unsafe {
                fscanf(f, c"%*[^\n]%*[\n]".as_ptr());
            }
            set_errno(34);
            return ptr::null_mut();
        }
        if bytes.len() > i32::MAX as usize {
            continue;
        }
        let size = bytes.len() + 1;
        let places = fields(bytes);
        let [a, b, c, _, e, _, g, h] = places;
        let comment = bytes.get(a).copied() == Some(b'#');
        let empty = b == bytes.len();
        unsafe {
            sscanf(
                line.add(h),
                c" %d %d".as_ptr(),
                &raw mut (*m).freq,
                &raw mut (*m).pass,
            );
        }
        if comment || empty {
            continue;
        }
        unsafe {
            separate(filled(line.cast(), size), places);
            (&raw mut (*m).fs).write(Raw(line.add(a)));
            (&raw mut (*m).dir).write(Raw(line.add(c)));
            (&raw mut (*m).kind).write(Raw(line.add(e)));
            (&raw mut (*m).opts).write(Raw(line.add(g)));
        }
        return m;
    }
}
/// # Safety
/// The filename and mode are readable NUL-terminated C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setmntent(p: *const c_char, mode: *const c_char) -> *mut c_void {
    unsafe { fopen(p, mode) }
}
/// # Safety
/// A non-null FILE belongs to the caller and remains closable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn endmntent(f: *mut c_void) -> i32 {
    if !f.is_null() {
        unsafe {
            fclose(f);
        }
    }
    1
}
/// # Safety
/// FILE is live; ent is writable, and buf has n writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getmntent_r(
    f: *mut c_void,
    m: *mut Mnt,
    buf: *mut c_char,
    n: i32,
) -> *mut Mnt {
    parse(f, m, buf, n, None)
}
/// # Safety
/// FILE is live. Results use process-global scratch storage and cannot
/// be used across calls; callers serialize ownership of returned records.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getmntent(f: *mut c_void) -> *mut Mnt {
    let mut held = SCRATCH.enter();
    let mut line = mem::replace(&mut held.state_mut().line, NO_LINE);
    held.leave();
    let mut entry = NO_ENTRY;
    let own = Some((&mut line.text, &mut line.room));
    let found = !parse(f, &raw mut entry, ptr::null_mut(), 0, own).is_null();
    let mut held = SCRATCH.enter();
    let Scratch { line: kept, one } = held.state_mut();
    let other = mem::replace(kept, line);
    // Without an entry the strings of the last one stay, as in musl.
    one.freq = entry.freq;
    one.pass = entry.pass;
    let result = if found {
        *one = entry;
        &raw mut *one
    } else {
        ptr::null_mut()
    };
    held.leave();
    // Another call ended meanwhile and left its line.
    if !other.text.0.is_null() {
        // SAFETY: a block of `getline`, which the scratch no longer names.
        unsafe { free(other.text.0.cast()) };
    }
    result
}
/// # Safety
/// FILE and all four NUL-terminated entry strings are valid and live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn addmntent(f: *mut c_void, m: *const Mnt) -> i32 {
    if unsafe { fseek(f, 0, 2) } != 0 {
        return 1;
    }
    let m = unsafe { &*m };
    i32::from(
        unsafe {
            fprintf(
                f,
                c"%s\t%s\t%s\t%s\t%d\t%d\n".as_ptr(),
                m.fs.0,
                m.dir.0,
                m.kind.0,
                m.opts.0,
                m.freq,
                m.pass,
            )
        } < 0,
    )
}
const _: () = {
    assert!(size_of::<Ghost<int>>() == 0);
    assert!(size_of::<Tracked<&PointsTo<Raw<c_char>>>>() == 0);
    assert!(size_of::<Tracked<&Cells<u8>>>() == 0);
};

verus! {
/// # Safety
/// The caller lends the options field and both strings through their terminators.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hasmntopt(m: *const Mnt, key: *const u8,
    Tracked(field): Tracked<&PointsTo<Raw<c_char>>>,
    Ghost(n): Ghost<int>, Tracked(options): Tracked<&Cells<u8>>,
    Ghost(k): Ghost<int>, Tracked(name): Tracked<&Cells<u8>>,
) -> (r: *mut c_char)
    requires m@.addr + 24 <= usize::MAX, field.is_init(),
        field.ptr() == m.with_addr((m@.addr + 24) as usize) as *mut Raw<c_char>,
        caller::holds(*options, field.value().0 as *mut u8, n + 1), caller::ends(*options, n),
        caller::holds(*name, key as *mut u8, k + 1), caller::ends(*name, k),
    ensures
        forall|a:int| #[trigger] option_at(caller::content(*options,n),caller::content(*name,k),a) ==>
            r@.addr != 0 && r@.addr <= field.value().0@.addr + a,
        r@.addr != 0 ==> ({
        let p = field.value().0;
        let i = r@.addr as int - p@.addr as int;
        &&& 0 <= i && i + k <= n && r == p.with_addr(r@.addr)
        &&& option_at(caller::content(*options,n),caller::content(*name,k),i)
        &&& i == 0 || options.map[i - 1].value() == 44
        &&& forall|j: int| 0 <= j < k ==> #[trigger] name.map[j].value() == options.map[i + j].value()
    }),
{
    let p = ptr_ref(m.with_addr(m.addr() + 24) as *const Raw<c_char>, Tracked(field)).0;
    let b = Text::known(p as *const u8, Ghost(n), Tracked(options));
    let key_text = Text::known(key, Ghost(k), Tracked(name));
    let ghost text = b.rest();
    let ghost needle = key_text.rest();
    match locate(&b, &key_text) {
        Some(i) => {
            broadcast use {vstd::layout::layout_of_primitives, vstd::raw_ptr::group_raw_ptr_axioms};
            assert(text.len() == n && needle.len() == k);
            assert(i + k <= n);
            assert(caller::holds(*options, p as *mut u8, n + 1));
            assert(caller::width::<u8>() == 1);
            assert((n + 1) * caller::width::<u8>() == n + 1) by (nonlinear_arith)
                requires caller::width::<u8>() == 1;
            assert(p@.addr + n + 1 <= usize::MAX);
            proof {
                options.map.tracked_borrow(0).is_nonnull();
                assert(options.map[0].ptr()@.addr == p@.addr);
            }
            assert(i == 0 || options.map[i - 1].value() == 44);
            assert forall|j: int| 0 <= j < k implies #[trigger] name.map[j].value() == options.map[i + j].value() by {
                assert(needle[j] == text[i + j]);
            }
            let answer = p.with_addr(p.addr() + i);
            assert(answer@.addr == p@.addr + i && answer == p.with_addr(answer@.addr));
            answer
        },
        None => ptr::null_mut(),
    }
}
}
