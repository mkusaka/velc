//! Checked Linux/x86_64 DSO image geometry. Only immutable regular
//! files provided by a trusted caller are supported. No path search.
//! The mapping step reserves a private inaccessible range *first*: any
//! MAP_FIXED replacement stays within that reservation, never another VMA.
#[cfg(verus_keep_ghost)]
use super::layout::sealed_pages;
use super::layout::{Header, Image, MACHINE, PAGE, Program, Span, describe, ehdr, phdr};
use super::space::Space;
#[cfg(verus_keep_ghost)]
use super::space::{page_ceil, page_floor, whole_pages};
use super::tables::{Module, metadata};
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
        &&& self.regions[0].start==0 && self.regions[0].perm==1 && self.regions[0].stop>=64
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
fn inspect(file:Span)->(r:Option<Blueprint>)
    requires file.fixed()
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().length==file.hi-file.lo
{
    if file.lo<PAGE || !file.has(file.lo,64) || file.hi-file.lo>LIMIT {return None;}
    let len=file.hi-file.lo;
    let h=unsafe {ehdr(file.lo,file.right)};
    if !header_ok(&h) {return None;}
    let bytes=64+(h.phnum as usize)*56;
    let table=Span::at(file.lo,64,(h.phnum as usize)*56,file.right);
    if !file.contains(table) {return None;}
    let empty=Segment{start:0,stop:0,offset:0,file_stop:0,init_end:0,zero_end:0,perm:0};
    let mut regions=[empty;4];
    let mut count=0usize;
    let mut extent=0usize;
    let mut at=table.lo;
    while at<table.hi
        invariant
            table.valid(),table.fixed(),table.lo<=at<=table.hi,bytes>=64,
            count>0 ==> regions[0].start==0 && regions[0].perm==1 && regions[0].stop>=64,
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
    fn munmap(start: usize, n: usize) -> i32;
}

verus! {
/// An address range that the kernel gave to this load and to nobody else.
#[verifier::external_body]
pub tracked struct Reserve {}

impl Reserve {
    pub uninterp spec fn at(self)->int;
    pub uninterp spec fn len(self)->int;
    /// The protection of the page at an address, zero for no access.
    pub uninterp spec fn perm(self,p:int)->int;
    pub open spec fn has(self,p:int,n:int)->bool {
        self.at()<=p && 0<n && p+n<=self.at()+self.len()
    }
}

/// The duty to unmap a range, or to leave it mapped for good.
#[verifier::external_body]
pub tracked struct Lease {}

impl Lease {
    pub uninterp spec fn at(self)->int;
    pub uninterp spec fn len(self)->int;
}

/// `mmap` without `MAP_FIXED`: a range that nobody uses, without access.
#[verifier::external_body]
fn reserve(length:usize)->(r:(usize,Tracked<Reserve>))
    ensures r.0!=usize::MAX ==> r.0 as int+length<=usize::MAX && r.0%PAGE==0 &&
        r.1@.at()==r.0 && r.1@.len()==length,
{
    // SAFETY: a mapping at a free place changes no memory that is in use.
    (unsafe {mmap(0,length,0,0x22,-1,0)},Tracked::assume_new())
}

/// The bytes of a file, to be read only. A page that the file is too short for
/// ends the process.
#[verifier::external_body]
fn view(fd:i32,length:usize)->(r:(usize,Tracked<&'static Space>,Tracked<Lease>))
    ensures r.0!=usize::MAX ==> r.0 as int+length<=usize::MAX &&
        r.1@.text(r.0 as int,r.0+length) && r.2@.at()==r.0 && r.2@.len()==length,
{
    // SAFETY: as in `reserve`.
    (unsafe {mmap(0,length,1,2,fd,0)},Tracked::assume_new(),Tracked::assume_new())
}

// Linux replaces only the selected page range in a reservation held
// exclusively by this load attempt. FD ownership/immutability is external.
#[verifier::external_body]
unsafe fn replace(start:usize,length:usize,perm:i32,fd:i32,offset:usize,Tracked(space):Tracked<&mut Reserve>)->(r:bool)
    requires
        old(space).has(start as int,length as int),start%PAGE==0,length%PAGE==0,
        perm==1||perm==3||perm==5,offset<=LIMIT,offset%PAGE==0,
        fd>=0 || (fd== -1 && perm==3 && offset==0)
    ensures
        final(space).at()==old(space).at(),final(space).len()==old(space).len(),
        r ==> forall|p:int| #[trigger] final(space).perm(p)==
            (if start<=p<start+length {perm as int} else {old(space).perm(p)}),
{
    let flags=if fd<0 {0x32i32} else {0x12i32};
    (unsafe {mmap(start,length,perm,flags,fd,offset as i64)})==start
}

#[verifier::external_body]
unsafe fn zero_tail(start:usize,length:usize,Tracked(space):Tracked<&Reserve>)
    requires space.has(start as int,length as int),length<PAGE,
        forall|p:int| start<=p<start+length ==> #[trigger] space.perm(p)==3
{
    unsafe {core::ptr::write_bytes(core::ptr::with_exposed_provenance_mut::<u8>(start),0,length);}
}

/// `munmap` of a range that nothing refers to yet.
#[verifier::external_body]
fn unmap(at:usize,length:usize,Tracked(space):Tracked<Reserve>)
    requires space.at()==at,space.len()==length
{
    // SAFETY: the whole range is given up.
    unsafe {munmap(at,length)};
}

/// `munmap` of a range that a space was made of.
///
/// # Safety
/// Nothing uses the space afterwards: no span of it is read, and no record of
/// the image stays in the tables of the loader. The lease shows that the
/// range is this one, and that it is unmapped at most once.
#[verifier::external_body]
pub unsafe fn give_up(at:usize,length:usize,Tracked(lease):Tracked<Lease>)
    requires lease.at()==at,lease.len()==length
{
    // SAFETY: the condition above.
    unsafe {munmap(at,length)};
}

/// No page of the range is replaced from here on. What the kernel mapped
/// without write access stays as it is, as long as nobody changes the file.
#[verifier::external_body]
#[inline(always)]
fn settle(Tracked(range):Tracked<Reserve>)->(r:(Tracked<&'static Space>,Tracked<Lease>))
    ensures
        forall|p:int| range.has(p,1) && (range.perm(p)==1 || range.perm(p)==5) ==> #[trigger] r.0@.fixed(p),
        forall|p:int| range.has(p,1) && range.perm(p)==3 ==> #[trigger] r.0@.open(p),
        r.1@.at()==range.at(),r.1@.len()==range.len(),
{
    (Tracked::assume_new(),Tracked::assume_new())
}

impl Blueprint {
    /// The first `n` regions are at their places behind `at`.
    pub open spec fn placed(&self,at:int,space:Reserve,n:int)->bool {
        forall|i:int,p:int| 0<=i<n && at+self.regions[i].start<=p<at+self.regions[i].stop ==>
            (#[trigger] self.regions[i]).perm==#[trigger] space.perm(p)
    }
    /// The same after the last one, as far as a reader needs it.
    pub open spec fn covers(&self,at:int,space:Space)->bool {
        forall|i:int| 0<=i<self.count ==> {
            let x=#[trigger] self.regions[i];
            if x.perm==3 {space.cells(at+x.start,at+x.stop)} else {space.text(at+x.start,at+x.stop)}
        }
    }
}

#[allow(clippy::collapsible_if,clippy::manual_is_multiple_of)]
fn install(plan:&Blueprint,at:usize,fd:i32,Tracked(space):Tracked<&mut Reserve>)->(done:bool)
    requires plan.valid(),old(space).at()==at,old(space).len()==plan.extent,
        at%PAGE==0,at as int+plan.extent<=usize::MAX
    ensures final(space).at()==at,final(space).len()==plan.extent,
        done ==> plan.placed(at as int,*final(space),plan.count as int)
{
    if fd<0 {return false;}
    let mut i=0usize;
    let ghost mut previous=0int;
    while i<plan.count && i<4
        invariant
            plan.valid(),at%PAGE==0,at as int+plan.extent<=usize::MAX,fd>=0,
            space.at()==at,space.len()==plan.extent,
            i<=plan.count,i==0 ==> previous==0,
            i>0 ==> previous==plan.regions[i-1].stop,
            forall|j:int| 0<=j<i ==> (#[trigger] plan.regions[j]).stop<=previous,
            plan.placed(at as int,*space,i as int)
        decreases plan.count-i
    {
        let r=plan.regions[i];
        assert(r.valid(plan.length));
        let start=at+r.start;
        let mid=at+r.file_stop;
        let stop=at+r.stop;
        assert(at+previous<=start);
        let ghost before=*space;
        if start<mid {
            if !unsafe {replace(start,mid-start,r.perm,fd,r.offset,Tracked(space))} {return false;}
            if r.init_end<r.zero_end {
                unsafe {zero_tail(at+r.init_end,r.zero_end-r.init_end,Tracked(space))};
            }
        }
        if mid<stop {
            if !unsafe {replace(mid,stop-mid,3,-1,0,Tracked(space))} {return false;}
        }
        proof {
            assert forall|j:int,p:int| 0<=j<=i && at+plan.regions[j].start<=p<at+plan.regions[j].stop implies
                (#[trigger] plan.regions[j]).perm==#[trigger] space.perm(p) by {
                if j<i {assert(p<at+previous);assert(before.perm(p)==plan.regions[j].perm);}
            };
            previous=r.stop as int;
        }
        i+=1;
    }
    true
}

/// Whether one region of the plan has all pages of a range.
fn within(plan:&Blueprint,at:usize,w:Span,writable:bool)->(r:bool)
    requires plan.valid(),at as int+plan.extent<=usize::MAX,at%PAGE==0,plan.covers(at as int,*w.right@)
    ensures r ==> if writable {w.right@.cells(page_floor(w.lo as int),page_ceil(w.hi as int))} else {w.fixed()}
{
    let mut i=0usize;
    while i<plan.count && i<4
        invariant plan.valid(),at as int+plan.extent<=usize::MAX,at%PAGE==0,plan.covers(at as int,*w.right@)
        decreases plan.count-i
    {
        if holds(plan,at,i,w,writable) {return true;}
        i+=1;
    }
    false
}

/// Whether region `i` of the plan has all pages of a range.
#[inline(always)]
fn holds(plan:&Blueprint,at:usize,i:usize,w:Span,writable:bool)->(r:bool)
    requires i<plan.count,plan.valid(),at as int+plan.extent<=usize::MAX,at%PAGE==0,plan.covers(at as int,*w.right@)
    ensures r ==> if writable {w.right@.cells(page_floor(w.lo as int),page_ceil(w.hi as int))} else {w.fixed()}
{
    if i>=4 {return false;}
    let x=plan.regions[i];
    assert(x.valid(plan.length));
    if (x.perm==3)==writable && at+x.start<=w.lo && w.hi<=at+x.stop {
        proof {
            let (lo,hi)=(at+x.start,at+x.stop);
            assert(lo%(PAGE as int)==0 && hi%(PAGE as int)==0);
            whole_pages(lo,hi,w.lo as int,w.hi as int);
        }
        return true;
    }
    false
}

/// Whether every range of an image is in a region of the plan that fits it.
fn agrees(plan:&Blueprint,at:usize,image:&Image)->(r:bool)
    requires plan.valid(),at%PAGE==0,at as int+plan.extent<=usize::MAX,
        image.shaped(),plan.covers(at as int,image.space())
    ensures r ==> image.valid()
{
    if !within(plan,at,image.ro,false) || !within(plan,at,image.text,false) ||
       (image.constants.lo!=0 && !within(plan,at,image.constants,false)) ||
       !within(plan,at,image.data,true) {return false;}
    proof {sealed_pages(*image);}
    true
}

/// The tables of the mapped file. The file was read once more by the kernel, so
/// its headers have to say again what the plan was made from.
fn recorded(plan:&Blueprint,at:usize,right:Tracked<&'static Space>)->(r:Option<Module>)
    requires plan.valid(),PAGE<=at,at%PAGE==0,at as int+plan.extent<=usize::MAX,plan.covers(at as int,*right@)
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().image.base==at
{
    let first=plan.regions[0];
    assert(first.valid(plan.length) && first.stop<=plan.extent);
    let h=unsafe {ehdr(at,right)};
    if 64+(h.phnum as usize)*56>first.stop {return None;}
    let image=describe(at,false,true,right)?;
    if !agrees(plan,at,&image) {return None;}
    metadata(image,false,true)
}

/// An image that this load mapped.
pub struct Placed {pub module:Module,pub lease:Tracked<Lease>}

/// Read the plan of an open file of this length.
pub fn plan(fd:i32,length:usize)->(r:Option<Blueprint>)
    requires 64<=length<=LIMIT
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().length==length
{
    let (at,right,Tracked(lease))=view(fd,length);
    if at==usize::MAX {return None;}
    let result=inspect(Span::at(at,0,length,right));
    // SAFETY: a plan has numbers only.
    unsafe {give_up(at,length,Tracked(lease))};
    result
}

/// Map a file as planned. After a failure nothing stays mapped.
pub fn place(plan:&Blueprint,fd:i32)->(r:Option<Placed>)
    requires plan.valid()
    ensures r matches Some(x) ==> x.module.valid() &&
        x.lease@.at()==x.module.image.base && x.lease@.len()==plan.extent
{
    let (at,Tracked(mut space))=reserve(plan.extent);
    if at==usize::MAX {return None;}
    if at<PAGE || !install(plan,at,fd,Tracked(&mut space)) {
        unmap(at,plan.extent,Tracked(space));
        return None;
    }
    let ghost old=space;
    let (right,lease)=settle(Tracked(space));
    proof {
        assert forall|i:int| 0<=i<plan.count implies {
            let x=#[trigger] plan.regions[i];
            if x.perm==3 {right@.cells(at+x.start,at+x.stop)} else {right@.text(at+x.start,at+x.stop)}
        } by {
            let x=plan.regions[i];
            assert(plan.regions[(i as usize) as int].valid(plan.length));
            assert forall|p:int| at+x.start<=p<at+x.stop implies x.perm==#[trigger] old.perm(p) && old.has(p,1) by {};
        };
    }
    match recorded(plan,at,right) {
        Some(module)=>Some(Placed{module,lease}),
        None=>{
            // SAFETY: the tables of the image are gone.
            unsafe {give_up(at,plan.extent,lease)};
            None
        }
    }
}
}
