//! Checked Linux/x86_64 DSO image geometry. Only immutable regular
//! files provided by a trusted caller are supported. No path search.
//! The mapping step reserves a private inaccessible range *first*: any
//! MAP_FIXED replacement stays within that reservation, never another VMA.
use super::layout::{Header, MACHINE, PAGE, Program, Span, ehdr, phdr};
use vstd::prelude::*;

verus! {
pub const LIMIT:usize=536870912;

#[derive(Clone,Copy)]
pub struct Segment {
    pub start:usize, pub stop:usize, pub offset:usize,
    pub file_stop:usize, pub init_end:usize, pub zero_end:usize, pub perm:i32
}
impl Segment {
    pub open spec fn valid(self,file_len:usize)->bool {
        &&& self.start<self.stop<=LIMIT
        &&& self.start%PAGE==0 && self.stop%PAGE==0 && self.offset%PAGE==0
        &&& self.start<=self.file_stop<=self.stop && self.file_stop%PAGE==0
        &&& self.start<=self.init_end<=self.zero_end<=self.file_stop
        &&& self.offset as int+self.init_end-self.start<=file_len
        &&& self.file_stop as int-self.init_end<PAGE
        &&& self.perm==1 || self.perm==3 || self.perm==5
        &&& (self.init_end<self.zero_end || self.file_stop<self.stop) ==> self.perm==3
    }
}

#[allow(clippy::manual_is_multiple_of)]
fn ceil_page(n:usize)->(r:usize)
    requires n<=LIMIT
    ensures n<=r<=LIMIT,r%PAGE==0,(r as int)<n as int+PAGE
{
    if n%PAGE==0 {n} else {n-n%PAGE+PAGE}
}

#[allow(clippy::manual_is_multiple_of)]
fn segment(p:&Program,file_len:usize)->(r:Option<Segment>)
    ensures r.is_some() ==> {
        let x=r.unwrap();
        &&& x.valid(file_len)
        &&& x.start<=p.vaddr<x.start as int+PAGE
        &&& x.stop>=p.vaddr as int+p.memsz
        &&& x.init_end==p.vaddr as int+p.filesz
        &&& x.offset as int+p.vaddr-x.start==p.offset
        &&& (p.flags==5 ==> x.perm==5)
        &&& (p.flags==6 ==> x.perm==3)
        &&& (p.flags==4 ==> x.perm==1)
    }
{
    if p.memsz==0 || p.filesz>p.memsz || p.vaddr>LIMIT || p.memsz>LIMIT-p.vaddr ||
       p.offset>file_len || p.filesz>file_len-p.offset || p.align>PAGE ||
       p.offset%PAGE!=p.vaddr%PAGE {return None;}
    let perm=match p.flags {4=>1i32,5=>5,6=>3,_=>return None};
    if p.filesz!=p.memsz && perm!=3 {return None;}
    let start=p.vaddr-p.vaddr%PAGE;
    let offset=p.offset-p.offset%PAGE;
    let end=p.vaddr+p.memsz;
    let stop=ceil_page(end);
    let init_end=p.vaddr+p.filesz;
    let file_stop=ceil_page(init_end);
    let zero_end=if end<file_stop {end} else {file_stop};
    Some(Segment{start,stop,offset,file_stop,init_end,zero_end,perm})
}

pub struct Blueprint {
    pub regions:[Segment;4], pub count:usize, pub extent:usize, pub length:usize
}
impl Blueprint {
    pub open spec fn valid(&self)->bool {
        &&& 3<=self.count<=4
        &&& PAGE<=self.extent<=LIMIT && self.extent%PAGE==0
        &&& 64<=self.length<=LIMIT
        &&& forall|i:usize| i<self.count ==>
            (#[trigger] self.regions[i as int]).valid(self.length) &&
            self.regions[i as int].stop<=self.extent &&
            (i>0 ==> self.regions[i as int].start>=self.regions[i-1].stop)
    }
}

fn header_ok(h:&Header)->(r:bool)
    ensures r ==> h.kind==3 && h.machine==MACHINE && h.entry==0 && h.phoff==64 &&
        h.phentsize==56 && 0<h.phnum<=256
{
    h.ident & 0x00ff_ffff_ffff_ffff == 0x0001_0102_464c_457fu64 &&
    h.kind==3 && h.machine==MACHINE && h.version==1 && h.entry==0 &&
    h.ehsize==64 && h.phoff==64 && h.phentsize==56 && h.phnum>0 && h.phnum<=256
}

#[allow(clippy::manual_is_multiple_of,clippy::question_mark)]
pub unsafe fn inspect(file:Span)->(r:Option<Blueprint>)
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().length==file.hi-file.lo
{
    if file.lo<PAGE || !file.has(file.lo,64) || file.hi-file.lo>LIMIT {return None;}
    let len=file.hi-file.lo;
    let h=unsafe {ehdr(file.lo)};
    if !header_ok(&h) {return None;}
    let bytes=64+(h.phnum as usize)*56;
    let table=Span::at(file.lo,64,(h.phnum as usize)*56);
    if !file.contains(table) {return None;}
    let empty=Segment{start:0,stop:0,offset:0,file_stop:0,init_end:0,zero_end:0,perm:0};
    let mut regions=[empty;4];
    let mut count=0usize;
    let mut extent=0usize;
    let mut at=table.lo;
    while at<table.hi
        invariant
            table.valid(),table.lo<=at<=table.hi,
            64<=len<=LIMIT,count<=4,extent<=LIMIT,extent%PAGE==0,
            count>0 ==> extent==regions[count-1].stop && extent>=PAGE,
            forall|i:usize| i<count ==> (#[trigger] regions[i as int]).valid(len) &&
                regions[i as int].stop<=extent &&
                (i>0 ==> regions[i as int].start>=regions[i-1].stop)
        decreases table.hi-at
    {
        if table.hi-at<56 {return None;}
        let p=unsafe {phdr(table,at)};
        if p.typ==1 {
            let Some(x)=segment(&p,len) else {return None;};
            if count>=4 || x.start<extent {return None;}
            if count==0 && (p.vaddr!=0 || p.offset!=0 || p.flags!=4 || p.filesz<bytes) {return None;}
            proof {
                if count>0 {assert(x.start>=regions[count-1].stop);}
            }
            regions[count]=x;
            extent=x.stop;
            count+=1;
        } else if p.typ==3 || (p.typ==7 && (p.filesz>p.memsz || p.offset>len || p.filesz>len-p.offset)) || (p.typ==0x6474e551 && p.flags&1!=0) {return None;}
        at+=56;
    }
    if count<3 {return None;}
    Some(Blueprint{regions,count,extent,length:len})
}
}

unsafe extern "C" {
    fn mmap(start: usize, length: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> usize;
}

verus! {
// Linux replaces only the selected page range in a reservation held
// exclusively by this load attempt. FD ownership/immutability is external.
#[verifier::external_body]
unsafe fn replace(_reserve:Span,start:usize,length:usize,perm:i32,fd:i32,offset:usize)->bool
    requires
        _reserve.permits(start,length),start%PAGE==0,length%PAGE==0,
        perm==1||perm==3||perm==5,offset<=LIMIT,offset%PAGE==0,
        fd>=0 || (fd== -1 && perm==3 && offset==0)
{
    let flags=if fd<0 {0x32i32} else {0x12i32};
    (unsafe {mmap(start,length,perm,flags,fd,offset as i64)})==start
}

#[verifier::external_body]
unsafe fn zero_tail(_slot:Span,start:usize,length:usize)
    requires _slot.permits(start,length),length<PAGE
{
    unsafe {core::ptr::write_bytes(core::ptr::with_exposed_provenance_mut::<u8>(start),0,length);}
}

// The loop needs slightly more than the default solver budget on AArch64.
#[verifier::rlimit(40)]
#[allow(clippy::collapsible_if,clippy::manual_is_multiple_of)]
pub unsafe fn install(plan:&Blueprint,reserve:Span,fd:i32)->bool
    requires plan.valid()
{
    if plan.count>4 || fd<0 || reserve.lo<PAGE || reserve.lo%PAGE!=0 || reserve.hi<=reserve.lo ||
       reserve.hi-reserve.lo!=plan.extent {return false;}
    let mut i=0usize;
    let ghost mut previous=reserve.lo;
    while i<plan.count
        invariant
            plan.valid(),reserve.lo>=PAGE,reserve.lo%PAGE==0,
            reserve.lo as int+plan.extent==reserve.hi,fd>=0,
            i<=plan.count,previous>=reserve.lo,
            i==0 ==> previous==reserve.lo,
            i>0 ==> previous as int==reserve.lo as int+plan.regions[i-1].stop
        decreases plan.count-i
    {
        let r=plan.regions[i];
        assert(r.valid(plan.length));
        let start=reserve.lo+r.start;
        let mid=reserve.lo+r.file_stop;
        let stop=reserve.lo+r.stop;
        assert(previous<=start);
        if start<mid {
            if !unsafe {replace(reserve,start,mid-start,r.perm,fd,r.offset)} {return false;}
            if r.init_end<r.zero_end {
                assert(r.perm==3);
                let file_window=Span{lo:start,hi:mid};
                unsafe {zero_tail(file_window,reserve.lo+r.init_end,r.zero_end-r.init_end)};
            }
        }
        if mid<stop {
            if !unsafe {replace(reserve,mid,stop-mid,3,-1,0)} {return false;}
        }
        proof {previous=stop;}
        i+=1;
    }
    true
}
}
