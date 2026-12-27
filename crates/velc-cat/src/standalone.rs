#![no_std]
// Verus reasons over explicit branches and indices.
#![allow(
    clippy::len_zero,
    clippy::manual_map,
    clippy::manual_range_contains,
    clippy::question_mark
)]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Room, Text, at, at_mut, ended, head, measured, tail, tail_mut};
use core::{
    ffi::{c_char, c_void},
    ptr, slice,
};
use files::__velc_open_plain;
use vstd::prelude::*;
const BAD: *mut c_void = usize::MAX as *mut c_void;
#[cfg(target_arch = "x86_64")]
#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    nlink: u64,
    mode: u32,
    uid: u32,
    gid: u32,
    pad: u32,
    rdev: u64,
    len: i64,
    tail: [u64; 11],
}
#[cfg(target_arch = "aarch64")]
#[repr(C)]
struct Stat {
    dev: u64,
    ino: u64,
    mode: u32,
    nlink: u32,
    uid: u32,
    gid: u32,
    rdev: u64,
    pad: u64,
    len: i64,
    tail: [u64; 9],
}
#[cfg(target_arch = "x86_64")]
const _: () = assert!(size_of::<Stat>() == 144 && core::mem::offset_of!(Stat, len) == 48);
#[cfg(target_arch = "aarch64")]
const _: () = assert!(size_of::<Stat>() == 128 && core::mem::offset_of!(Stat, len) == 48);
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn fstat(fd: i32, st: *mut Stat) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    fn mmap(a: *mut c_void, n: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> *mut c_void;
    fn mprotect(a: *mut c_void, n: usize, prot: i32) -> i32;
    fn munmap(a: *mut c_void, n: usize) -> i32;
    fn getenv(n: *const c_char) -> *mut c_char;
    fn nl_langinfo(item: i32) -> *mut c_char;
    fn __getauxval(k: usize) -> usize;
    fn __errno_location() -> *mut i32;
}
verus! {
const HEAD:usize=20;
/// A catalogue in memory starts with its length, which `catclose` needs.
const PREFIX:usize=8;
const PATH:usize=4096;

fn secure_policy(flag:usize,failed:bool)->(r:bool)
 ensures r==(flag!=0 || failed)
{flag!=0 || failed}
fn room(n:usize,at:usize,need:usize)->(b:bool)
 ensures b==(at as int+need as int<=n as int)
{at<=n && need<=n-at}
fn path_room(at:usize,len:usize)->(b:bool)
 ensures b==((at as int+len as int) < 4096)
{at<4096 && len<4096-at}
#[allow(clippy::manual_range_contains)]
fn header_size(n:usize,body:u32)->(b:bool)
 ensures b==(20int+body as int==n as int)
{n>=20 && n-20==body as usize}
fn word(b:&[u8],i:usize)->(r:Option<u32>)
 ensures r.is_some()==(i as int+4<=b.len() as int),
 r.is_some() ==> r.unwrap() as int==
   (b[i as int] as int*16777216)+(b[i as int+1] as int*65536)+(b[i as int+2] as int*256)+(b[i as int+3] as int)
{
 if !room(b.len(),i,4){return None;}
 let a=b.get(i).copied();
 let c=b.get(i+1).copied();
 let d=b.get(i+2).copied();
 let e=b.get(i+3).copied();
 match (a,c,d,e) {
  (Some(a),Some(c),Some(d),Some(e))=>Some(a as u32*16777216+c as u32*65536+d as u32*256+e as u32),
  _=>None
 }
}
fn records(n:usize,start:usize,count:usize)->(ok:bool)
 ensures ok==(start as int+count as int*12<=n as int)
{
 if start>n{return false;}
 let cap=(n-start)/12;
 proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod((n-start) as int,12);}
 count<=cap
}
fn bound(start:usize,_count:usize,i:usize,_n:usize)->(r:usize)
 requires i<_count,start as int+_count as int*12<=_n as int
 ensures r as int==start as int+i as int*12, r as int+12<=_n as int
{start+i*12}
#[allow(clippy::question_mark)]
fn find(b:&[u8],start:usize,count:usize,key:u32)->(res:Option<usize>)
 ensures res.is_some() ==> res.unwrap() as int+12<=b.len() as int && res.unwrap()>=start &&
  (res.unwrap()-start)%12==0 && (res.unwrap()-start)/12<count &&
  word_view(b@,res.unwrap() as int)==key as int
{
 if !records(b.len(),start,count){return None;}
 let mut lo=0usize;let mut hi=count;
 while lo<hi
 invariant 0<=lo<=hi<=count,start as int+count as int*12<=b.len() as int
 decreases hi-lo
 {
  let mid=lo+(hi-lo)/2;
  let at=bound(start,count,mid,b.len());
  if let Some(id)=word(b,at) {
   if id==key{
    proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse((at-start) as int,12,mid as int,0);}
    return Some(at);
   }
   if id<key{lo=mid+1;}else{hi=mid;}
  }else{return None;}
 }
 None
}
spec fn word_view(b:Seq<u8>,i:int)->int
{b[i] as int*16777216+b[i+1] as int*65536+b[i+2] as int*256+b[i+3] as int}
fn nul(b:&[u8],start:usize)->(r:Option<usize>)
 ensures r.is_some() ==> start<=r.unwrap()<b.len() && b[r.unwrap() as int]==0 &&
  forall|j:int| start<=j<r.unwrap() ==> #[trigger] b[j]!=0
{
 if start>=b.len(){return None;}
 let mut i=start;
 while i<b.len()
 invariant start<=i<=b.len(),forall|j:int| start<=j<i ==> #[trigger] b[j]!=0
 decreases b.len()-i
 {
  if b.get(i).copied()==Some(0){return Some(i);}
  i+=1;
 }
 None
}
}
verus! {
#[verifier::external_body]
fn err()->i32 {
 // SAFETY: the runtime owns an errno slot for every thread.
 unsafe{__errno_location().read()}
}
#[verifier::external_body]
fn e(v:i32) {
 // SAFETY: as in `err`.
 unsafe{__errno_location().write(v)}
}
/// Opens a file for reading.
#[verifier::external_body]
fn open_file(path:&Text<'_,u8>)->Option<i32> {
 // SAFETY: a `Text` ends with a zero.
 let fd=unsafe{__velc_open_plain(path.place().cast(),0x80800,0)};
 if fd<0{None}else{Some(fd)}
}
/// Closes a descriptor that came from `open_file`.
#[verifier::external_body]
fn close_file(fd:i32) {
 // SAFETY: no memory.
 unsafe{close(fd);}
}
/// The mode and the length of a file.
#[verifier::external_body]
fn status(fd:i32)->Option<(u32,i64)> {
 let mut st=core::mem::MaybeUninit::<Stat>::zeroed();
 // SAFETY: a live buffer with the layout of the kernel, and zero is a value of it.
 unsafe{
  if fstat(fd,st.as_mut_ptr())!=0{return None;}
  let st=st.assume_init();
  Some((st.mode,st.len))
 }
}
/// One `read` into the array.
#[verifier::external_body]
#[inline(always)]
fn fill(fd:i32,buf:&mut [u8])->isize {
 // SAFETY: the kernel writes only into the array.
 unsafe{read(fd,buf.as_mut_ptr().cast(),buf.len())}
}
/// Reads until the array is full. False for an error and for the end of the file.
#[verifier::exec_allows_no_decreases_clause]
fn read_into(fd:i32,buf:&mut [u8])->(full:bool)
 ensures final(buf).len()==old(buf).len(),
{
 let mut at=0;
 while at<buf.len()
 invariant at<=buf.len(),buf.len()==old(buf).len(),
 {
  let left=buf.len()-at;
  let r=fill(fd,tail_mut(buf,at));
  if r<0 && err()==4{continue;}
  if r<=0 || r as usize>left{return false;}
  at+=r as usize;
 }
 true
}

/// The right to a private mapping that starts with the length of what follows.
#[verifier::external_body]
tracked struct Mapping{}
impl Mapping {
 uninterp spec fn at(self)->*mut u8;
 uninterp spec fn size(self)->int;
 /// The bytes behind the length can be written.
 uninterp spec fn open(self)->bool;
 /// `n` bytes follow the length.
 spec fn covers(self,start:*mut u8,n:int)->bool {
  self.at()==start && self.size()==n && start@.addr+PREFIX+n<=usize::MAX
 }
}

/// A mapping that is written, with `n` bytes behind the length.
struct Region{
 start:*mut u8,
 n:usize,
 /// Read by proofs only, as in `Handle`.
 #[allow(dead_code)]
 right:Tracked<Mapping>,
}
#[verifier::external_body]
fn region(n:usize)->(r:Option<Region>)
 requires n<=4294967315,
 ensures r.is_some() ==> r.unwrap().n==n && r.unwrap().whole(),
{
 // SAFETY: a new mapping, which has room for the length.
 unsafe{
  let m=mmap(ptr::null_mut(),n+PREFIX,3,0x22,-1,0);
  if m==BAD{return None;}
  m.cast::<usize>().write(n);
  Some(Region{start:m.cast(),n,right:Tracked::assume_new()})
 }
}
impl Region {
 spec fn mapped(self)->bool {self.right@.covers(self.start,self.n as int)}
 spec fn whole(self)->bool {self.mapped() && self.right@.open()}
 /// The bytes behind the length.
 #[verifier::external_body]
 #[inline(always)]
 fn body(&mut self)->(r:&mut [u8])
  requires old(self).whole(),
  ensures r.len()==old(self).n,*final(self)==*old(self),
 {
  // SAFETY: the bytes of this mapping behind the length; a new mapping is zero.
  unsafe{slice::from_raw_parts_mut(self.start.add(PREFIX),self.n)}
 }
 /// Nobody can write the mapping any more, if the result is zero. After an error it is
 /// not known whether it can be written.
 #[verifier::external_body]
 #[inline(always)]
 fn protect(&mut self)->i32
  requires old(self).whole(),
  ensures final(self).mapped(),final(self).start==old(self).start,final(self).n==old(self).n,
 {
  // SAFETY: the whole mapping, which nobody else knows.
  unsafe{mprotect(self.start.cast(),self.n+PREFIX,1)}
 }
 /// The handle, which is the mapping from here on.
 fn seal(self)->Option<Handle>
  requires self.whole(),
 {
  let mut own=self;
  if own.protect()!=0{
   own.unmap();
   return None;
  }
  Some(Handle{start:own.start,n:Ghost(own.n as int),right:own.right})
 }
 #[verifier::external_body]
 fn unmap(self)
  requires self.mapped(),
 {
  // SAFETY: as in `seal`.
  unsafe{munmap(self.start.cast(),self.n+PREFIX);}
 }
}

/// A catalogue in memory, which nobody writes.
struct Handle{
 start:*mut u8,
 n:Ghost<int>,
 #[allow(dead_code)]
 right:Tracked<Mapping>,
}
impl Handle {
 #[verifier::type_invariant]
 spec fn whole(self) -> bool {self.right@.covers(self.start,self.n@)}
 closed spec fn place(self)->int {self.start@.addr as int}
 closed spec fn size(self)->int {self.n@}

 /// The catalogue of a program that has its handle.
 ///
 /// # Safety
 /// `start` came from `catopen`, and is not closed as long as the result or
 /// something borrowed from it is in use.
 #[verifier::external_body]
 #[inline(always)]
 unsafe fn given(start:*mut u8)->(r:Self)
  requires start@.addr+PREFIX<=usize::MAX,
  ensures r.place()==start@.addr,
 {
  Handle{start,n:Ghost::assume_new(),right:Tracked::assume_new()}
 }
 /// What the program gets.
 #[inline(always)]
 fn start(&self)->(r:*mut u8)
  ensures r@.addr==self.place(),
 {self.start}
 /// The bytes behind the length.
 #[inline(always)]
 fn bytes(&self)->(r:&[u8])
  ensures r.len()==self.size(),self.place()+PREFIX+r.len()<=usize::MAX,
 {
  proof{use_type_invariant(self);}
  contents(self.start,self.n,Tracked(self.right.borrow()))
 }
}
/// The bytes of a mapping behind the length.
#[verifier::external_body]
#[inline(always)]
fn contents(start:*mut u8,Ghost(n):Ghost<int>,Tracked(right):Tracked<&Mapping>)->(r:&[u8])
 requires right.covers(start,n),
 ensures r.len()==n,
{
 // SAFETY: the right to the mapping, which has the length at its start.
 unsafe{slice::from_raw_parts(start.add(PREFIX),start.cast::<usize>().read())}
}

/// The handle of a catalogue. Every error is ENOENT.
fn snapshot(path:&Text<'_,u8>)->Option<Handle> {
 let r=match open_file(path){
  Some(fd)=>{
   let r=snapshot_fd(fd);
   close_file(fd);
   r
  }
  None=>None,
 };
 if r.is_none(){e(2);}
 r
}
fn snapshot_fd(fd:i32)->Option<Handle> {
 let Some((mode,len))=status(fd) else{return None;};
 if mode&0xf000!=0x8000 || len<20 || len>4294967315{return None;}
 let n=len as usize;
 let mut header=[0u8;HEAD];
 if !read_into(fd,&mut header){return None;}
 if word(&header,0)!=Some(0xff88ff89){return None;}
 match word(&header,8){
  Some(b)=>if !header_size(n,b){return None;},
  None=>return None,
 }
 let Some(mut m)=region(n) else{return None;};
 let body=m.body();
 body[..HEAD].copy_from_slice(&header);
 if !read_into(fd,tail_mut(body,HEAD)){
  m.unmap();
  return None;
 }
 m.seal()
}

/// The place of the first `c`, or the length.
fn byte_pos(b:&[u8],c:u8)->(r:usize)
 ensures r<=b.len(),r<b.len() ==> b[r as int]==c,forall|j:int|0<=j<r ==> #[trigger] b[j]!=c,
{gettext::position(b,c)}
fn cut(b:&[u8],stops:&[u8])->(r:usize)
 ensures r<=b.len(),
{
 let mut n=b.len();
 let mut i=0;
 while i<stops.len()
 invariant n<=b.len(),i<=stops.len(),
 decreases stops.len()-i
 {
  let p=byte_pos(b,*at(stops,i));
  if p<n{n=p;}
  i+=1;
 }
 n
}
/// Writes the path that a part of NLSPATH stands for, with a zero at its end.
/// None if it is too long or asks for something unknown.
fn expand(template:&[u8],name:&[u8],lang:&[u8],out:&mut [u8;PATH])->(r:Option<usize>)
 ensures r.is_some() ==> r.unwrap()<PATH && final(out)@[r.unwrap() as int]==0,
{
 let mut i=0;
 let mut p=0;
 while p<template.len()
 invariant i<PATH,
 decreases template.len()-p
 {
  let text:&[u8]=if *at(template,p)!=b'%'{
   head(tail(template,p),1)
  }else{
   p+=1;
   if p>=template.len(){break;}
   match *at(template,p){
    b'N'=>name,
    b'L'=>lang,
    b'l'=>head(lang,cut(lang,b"_.@")),
    b't'=>{
     let from=cut(lang,b"_");
     let rest=if from<lang.len(){tail(lang,from+1)}else{tail(lang,from)};
     head(rest,cut(rest,b".@"))
    }
    b'c'=>b"UTF-8",
    b'%'=>head(tail(template,p),1),
    _=>return None,
   }
  };
  if !path_room(i,text.len()){return None;}
  Room::over(tail_mut(out,i)).copy(text);
  i+=text.len();
  p+=1;
 }
 *at_mut(out,i)=0;
 Some(i)
}
/// Tries each part of NLSPATH.
fn search(name:&Text<'_,u8>,n:&[u8],lang:&[u8],list:&[u8])->Option<Handle> {
 let mut path=list;
 let mut buf=[0u8;PATH];
 while path.len()>0
 decreases path.len()
 {
  let z=byte_pos(path,b':');
  let more=z<path.len();
  let Some(part)=path.get(..z) else{break;};
  // A part that cannot be used counts as an empty one if others follow, as in musl.
  let i=expand(part,n,lang,&mut buf);
  let k=match i{
   Some(i) if i>0=>snapshot(&ended(&buf,Ghost(i as int))),
   _=>if more{snapshot(name)}else{break;},
  };
  if k.is_some(){return k;}
  if !more{break;}
  path=tail(path,z+1);
 }
 None
}
}
/// # Safety
/// As for `measured`, or `p` is null.
unsafe fn str_at<'a>(p: *const c_char) -> &'a [u8] {
    if p.is_null() {
        b""
    } else {
        // SAFETY: the contract.
        unsafe { measured(p.cast()) }
    }
}
fn secure() -> bool {
    let previous = err();
    e(0);
    // SAFETY: the function has no precondition.
    let flag = unsafe { __getauxval(23) };
    let failed = err() != 0;
    e(previous);
    secure_policy(flag, failed)
}
/// # Safety
/// Name is a readable NUL-terminated C string. Env and locale lifetime obey
/// their existing public C synchronization rules.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catopen(name: *const c_char, oflag: i32) -> *mut c_void {
    // SAFETY: the contract.
    let (n, text) = unsafe { (str_at(name), Text::bytes(name.cast())) };
    let r = if byte_pos(n, b'/') < n.len() {
        snapshot(&text)
    } else if secure() {
        None
    } else {
        // SAFETY: constant names, and the strings that these functions give out
        // stay for the call, by the contract.
        unsafe {
            let path = getenv(c"NLSPATH".as_ptr());
            if path.is_null() {
                None
            } else {
                let lang = if oflag != 0 {
                    nl_langinfo((5 << 16) | 65535)
                } else {
                    getenv(c"LANG".as_ptr())
                };
                search(&text, n, str_at(lang), str_at(path))
            }
        }
    };
    r.map_or_else(
        || {
            e(2);
            BAD
        },
        |catalogue| catalogue.start().cast(),
    )
}
verus! {
#[allow(clippy::question_mark)]
fn entry(b:&[u8],set:u32,msg:u32)->(r:Option<usize>)
 ensures r.is_some() ==> r.unwrap()<b.len() &&
 (exists|i:int| r.unwrap()<=i<b.len() && #[trigger] b[i]==0)
{
 if b.len()<20{return None;}
 let body=b.len()-20;
 let Some(nsets)=word(b,4) else{return None;};
 let Some(messages)=word(b,12) else{return None;};
 let Some(strings)=word(b,16) else{return None;};
 // The tables may come in any order.
 let (nsets,messages,strings)=(nsets as usize,messages as usize,strings as usize);
 if messages>body || strings>body{return None;}
 let Some(s)=find(b,20,nsets,set)else{return None;};
 let Some(count)=word(b,s+4)else{return None;};
 let Some(first)=word(b,s+8)else{return None;};
 let (count,first)=(count as usize,first as usize);
 if !records(b.len(),20+messages,first){return None;}
 let Some(m)=find(b,20+messages+12*first,count,msg)else{return None;};
 let Some(off)=word(b,m+8)else{return None;};
 let off=off as usize;
 if off>=body-strings{return None;}
 let at=20+strings+off;
 if let Some(_end)=nul(b,at){
  assert(exists|i:int| at<=i<b.len() && #[trigger] b[i]==0) by{
   assert(b[_end as int]==0);
  }
  Some(at)
 }else{None}
}
}
verus! {
/// A string in the catalogue, which ends in it.
#[inline(always)]
fn message(catalogue:&Handle,set:u32,msg:u32)->(r:Option<*mut u8>)
 ensures r.is_some() ==>
  catalogue.place()+PREFIX<=r.unwrap()@.addr<catalogue.place()+PREFIX+catalogue.size(),
{
 let b=catalogue.bytes();
 let d=catalogue.start();
 match entry(b,set,msg){
  Some(at)=>Some(d.with_addr(d.addr()+PREFIX+at)),
  None=>None,
 }
}
}
/// # Safety
/// d names a live handle and is not closed during lookup or while returned
/// message pointers remain in use. Def may be passed through without reading.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catgets(
    d: *mut c_void,
    set: i32,
    msg: i32,
    def: *const c_char,
) -> *mut c_char {
    if d == BAD || d.is_null() {
        e(9);
        return def.cast_mut();
    }
    // SAFETY: the contract.
    let catalogue = unsafe { Handle::given(d.cast()) };
    if let Some(p) = message(&catalogue, set as u32, msg as u32) {
        p.cast()
    } else {
        e(42);
        def.cast_mut()
    }
}
/// # Safety
/// d is a live handle; no users may race with close or retain its pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catclose(d: *mut c_void) -> i32 {
    if d == BAD || d.is_null() {
        e(9);
        return -1;
    }
    // SAFETY: the contract; the length is at the start.
    unsafe { munmap(d, d.cast::<usize>().read() + PREFIX) };
    0
}

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-contract/src/files.rs"]
mod files;
mod gettext;
