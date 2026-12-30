//! The matches, and the directories that are open. Both are lists of blocks of the C
//! allocator; the ghost state has the right to each block.
#[cfg(verus_keep_ghost)]
use super::{caller::Cells, path::MAX};
use super::{
    caller::{self, Room},
    heap,
    system::{Dir, Pattern},
};
use core::ptr::null_mut;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{Dealloc, PointsTo, PointsToRaw};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_read, ptr_mut_ref, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Match;
#[cfg(not(verus_keep_ghost))]
pub struct Open;

verus! {
/// A match; its name is behind it.
#[repr(C)]
pub struct Node {
    next: *mut Node,
}
/// A directory that is open.
#[repr(C)]
pub struct Frame {
    pub prev: *mut Frame,
    pub dir: Dir,
    /// The component that its entries have to match.
    pub component: Pattern,
    /// Where the pattern goes on behind the component.
    pub tail: usize,
    /// The length of the path in front of the entries.
    pub pos: usize,
    /// What errno was.
    pub errno: i32,
}
global layout Node is size==8,align==8;
global layout Frame is size==48,align==8;
pub const NODE:usize=8;

/// The memory of a match and the right to free it.
#[cfg(verus_keep_ghost)]
pub tracked struct Match {
    tracked cell:PointsTo<Node>,
    tracked name:Cells<u8>,
    ghost size:int,
    tracked right:Dealloc,
}
#[cfg(verus_keep_ghost)]
impl Match {
    spec fn at(self)->*mut Node {self.cell.ptr()}
    spec fn wf(self)->bool {
        &&& self.cell.is_init() && self.at()@.addr!=0 && 0<=self.size
        &&& self.at()@.addr+NODE+self.size<=usize::MAX
        &&& caller::holds(self.name,name_of(self.at()),self.size)
        &&& heap::frees(self.right,self.at(),NODE+self.size)
    }
    spec fn spells(self,text:Seq<u8>)->bool {
        &&& text.len()<self.size
        &&& forall|i:int| 0<=i<=text.len() ==> (#[trigger] self.name.map[i]).opt_value()
            == vstd::raw_ptr::MemContents::Init(if i<text.len() {text[i]} else {0})
    }
}
spec fn name_of(p:*mut Node)->*mut u8 {p.with_addr((p@.addr+NODE) as usize) as *mut u8}

spec fn marked_name(name:Seq<u8>,mark:bool)->Seq<u8> {
    if mark && name.len()>0 && name[name.len()-1]!=47 {name.push(47u8)} else {name}
}

/// A new block with this name and its terminating zero, if there is memory.
fn block(name:&[u8],mark:bool)->(r:Option<(*mut Node,Tracked<Match>)>)
    ensures r matches Some((p,one)) ==> one@.wf() && one@.at()==p && one@.cell.value().next==null_mut::<Node>()
        && one@.spells(marked_name(name@,mark))
{
    broadcast use {vstd::raw_ptr::group_raw_ptr_axioms,vstd::set_lib::range_set_properties};
    let n=name.len();
    if n>isize::MAX as usize-NODE-2 {return None;}
    let size=NODE+n+2;
    let (p,Tracked(memory))=heap::obtain::<Node>(size);
    let from=p.addr();
    // No block ends at the last address.
    if from==0||from>usize::MAX-size {return None;}
    heap::byte();
    proof {heap::aligned(from as int,8);}
    let tracked (memory,right)=memory.tracked_unwrap();
    let tracked (left,rest)=memory.split(Set::<int>::range(from as int,from+NODE));
    assert(rest.dom()=~=Set::<int>::range(from+NODE,from+size));
    let tracked mut cell=left.into_typed::<Node>(from);
    let text=p.with_addr(from+NODE) as *mut u8;
    let tracked bytes=heap::elements::<u8>(rest,text,0,n+2);
    let tracked mut cells=Cells{map:bytes};
    assert(caller::holds(cells,text,n+2));
    caller::copy(name,text,0,Ghost(n+2),Tracked(&mut cells));
    let ghost written=marked_name(name@,mark);
    let mut end=n;
    if mark&&n!=0&&name[n-1]!=47 {
        caller::put(text,end,47,Ghost(n+2),Tracked(&mut cells));
        end+=1;
    }
    assert(end==written.len());
    assert forall|i:int| 0<=i<end implies (#[trigger] cells.map[i]).opt_value()
        == vstd::raw_ptr::MemContents::Init(written[i]) by {};
    caller::put(text,end,0,Ghost(n+2),Tracked(&mut cells));
    ptr_mut_write(p,Tracked(&mut cell),Node{next:null_mut()});
    Some((p,Tracked(Match{cell,name:cells,size:n+2,right})))
}

pub struct Matches {
    head:*mut Node,
    last:*mut Node,
    count:usize,
    held:Tracked<Map<int,Match>>,
}
impl Matches {
    /// Match `i`, or null behind the last one.
    spec fn node(self,i:int)->*mut Node {if i<self.count {self.held@[i].at()} else {null_mut()}}
    pub closed spec fn wf(self)->bool {
        &&& forall|i:int| 0<=i<self.count ==> self.held@.dom().contains(i) && (#[trigger] self.held@[i]).wf()
            && self.held@[i].cell.value().next==self.node(i+1)
        &&& self.head==self.node(0)
        &&& self.last==if self.count==0 {null_mut()} else {self.held@[self.count-1].at()}
    }
    pub closed spec fn len(self)->int {self.count as int}
    pub fn new()->(r:Self)
        ensures r.wf(),r.len()==0
    {Self{head:null_mut(),last:null_mut(),count:0,held:Tracked(Map::tracked_empty())}}
    #[inline(always)]
    pub fn count(&self)->(r:usize)
        ensures r==self.len()
    {self.count}
    /// Append a copy of this name, with a slash if there is none at its end and it is
    /// to be marked. False if there is no memory.
    #[inline(always)]
    fn append(&mut self,name:&[u8],mark:bool)->(r:bool)
        requires old(self).wf()
        ensures final(self).wf(),r ==> final(self).len()==old(self).len()+1,!r ==> final(self).len()==old(self).len()
    {
        if self.count==usize::MAX {return false;}
        let Some((p,one))=block(name,mark) else {return false;};
        self.link(p,one);
        true
    }
    #[inline(always)]
    fn link(&mut self,p:*mut Node,Tracked(one):Tracked<Match>)
        requires old(self).wf(),one.wf(),one.at()==p,one.cell.value().next==null_mut::<Node>(),old(self).count<usize::MAX
        ensures final(self).wf(),final(self).count==old(self).count+1
    {
        let ghost before=*self;
        if self.count==0 {
            self.head=p;
        } else {
            assert(before.held@[before.count-1].wf());
            let tracked mut last=self.held.borrow_mut().tracked_remove(before.count-1);
            ptr_mut_write(self.last,Tracked(&mut last.cell),Node{next:p});
            proof {self.held.borrow_mut().tracked_insert(before.count-1,last);}
        }
        self.last=p;
        self.count+=1;
        proof {
            self.held.borrow_mut().tracked_insert(before.count as int,one);
            assert forall|i:int| 0<=i<self.count implies self.held@.dom().contains(i) && (#[trigger] self.held@[i]).wf()
                && self.held@[i].cell.value().next==self.node(i+1) by {
                if i<before.count {
                    assert(before.held@[i].wf());
                    assert(before.held@[i].cell.value().next==before.node(i+1));
                }
                if i+1<before.count {assert(before.held@[i+1].wf());}
            }
        }
    }
    /// Free them all.
    #[inline(always)]
    fn discard(self)
        requires self.wf()
    {
        let ghost all=self;
        let Matches{head:mut p,held:Tracked(held),..}=self;
        let tracked mut held=held;
        let ghost mut i=0int;
        while p.addr()!=0
            invariant 0<=i<=all.count,p==all.node(i),all.wf(),
                forall|j:int| #![trigger held.dom().contains(j)] #![trigger held[j]] i<=j ==>
                    held.dom().contains(j)==all.held@.dom().contains(j) && held[j]==all.held@[j]
            decreases all.count-i
        {
            assert(i<all.count);
            assert(all.held@[i].wf());
            let tracked one=held.tracked_remove(i);
            let next=ptr_ref(p,Tracked(&one.cell)).next;
            let ghost size=NODE+one.size;
            let tracked (bytes,right)=one.whole();
            // SAFETY: this is the whole block with its right.
            unsafe {heap::release(p,Ghost(size),Tracked(bytes),Tracked(right));}
            p=next;
            proof {i=i+1;}
        }
    }
    pub(super) closed spec fn published_name(self,i:int)->*mut u8 {name_of(self.node(i))}

    /// Give all names away, in order, leaving the other slots untouched.
    pub(super) fn publish(self,to:&mut Room<'_,*mut u8>,base:usize)
        requires self.wf(),base+self.len()<=old(to).all().len()
        ensures final(to).all().len()==old(to).all().len(),
            forall|j:int| 0<=j<final(to).all().len() ==> #[trigger] final(to).all()[j]
                == if base<=j<base+self.len() { vstd::raw_ptr::MemContents::Init(self.published_name(j-base)) }
                    else { old(to).all()[j] },
    {
        let mut p=self.head;
        let mut i=0usize;
        proof {to.fits();}
        while i<self.count
            invariant i<=self.count,p==self.node(i as int),self.wf(),base+self.count<=to.all().len()<=usize::MAX,
                to.all().len()==old(to).all().len(),
                forall|j:int| 0<=j<to.all().len() ==> #[trigger] to.all()[j]
                    == if base<=j<base+i { vstd::raw_ptr::MemContents::Init(self.published_name(j-base)) }
                        else { old(to).all()[j] },
            decreases self.count-i
        {
            assert(self.held@[i as int].wf());
            let address=p.with_addr(p.addr()+NODE) as *mut u8;
            assert(address==self.published_name(i as int));
            to.set(base+i,address);
            p=ptr_ref(p,Tracked(&self.held.borrow().tracked_borrow(i as int).cell)).next;
            i+=1;
        }
    }
}

// Keep x86-64 cleanup out of the entry. A free function also keeps the
// outlined symbol independent of ghost impl blocks.
#[cfg_attr(target_arch = "x86_64", cold, inline(never))]
#[cfg_attr(target_arch = "aarch64", inline(always))]
pub(super) fn discard_matches(found:Matches)
    requires found.wf()
{
    found.discard();
}

// On x86-64 share the allocation path between traversal and GLOB_NOCHECK.
#[cfg_attr(target_arch = "x86_64", inline(never))]
#[cfg_attr(target_arch = "aarch64", inline(always))]
pub(super) fn append_match(found:&mut Matches,name:&[u8],mark:bool)->(r:bool)
    requires old(found).wf()
    ensures final(found).wf(),r ==> final(found).len()==old(found).len()+1,
        !r ==> final(found).len()==old(found).len()
{
    found.append(name,mark)
}

/// Bytes whose values are lost.
#[cfg(verus_keep_ghost)]
proof fn plain(tracked cells:Cells<u8>,data:*mut u8,n:int)->(tracked r:PointsToRaw)
    requires caller::holds(cells,data,n),0<=n
    ensures r.is_range(data@.addr as int,n),r.provenance()==data@.provenance
{
    caller::layouts();
    let tracked mut map=cells.map;
    let ghost keys=Set::<int>::range(0,n);
    assert forall|i:int| 0<=i<n implies map.dom().contains(i) by {assert(cells.map[i].ptr()==caller::place(data,i));}
    assert(keys.subset_of(map.dom())) by {broadcast use vstd::set_lib::range_set_properties;}
    let tracked part=map.tracked_remove_keys(keys);
    assert(part.dom()=~=keys);
    assert forall|i:int| 0<=i<n implies (#[trigger] part[i]).ptr()==heap::place(data,i) by {
        broadcast use vstd::set_lib::range_set_properties;
        assert(keys.contains(i));
        assert(cells.map[i].ptr()==caller::place(data,i));
    }
    heap::bytes::<u8>(part,data,n)
}
impl Match {
    /// All bytes of the block.
    #[cfg(verus_keep_ghost)]
    proof fn whole(tracked self)->(tracked r:(PointsToRaw,Dealloc))
        requires self.wf()
        ensures r.0.is_range(self.at()@.addr as int,NODE+self.size),r.0.provenance()==self.at()@.provenance,r.1==self.right
    {
        broadcast use {vstd::raw_ptr::group_raw_ptr_axioms,vstd::set_lib::range_set_properties};
        let ghost p=self.at();
        let ghost size=self.size;
        let tracked Match{mut cell,name,right,..}=self;
        cell.leak_contents();
        let tracked rest=plain(name,name_of(p),size);
        let tracked all=cell.into_raw().join(rest);
        assert(all.dom()=~=Set::<int>::range(p@.addr as int,p@.addr+NODE+size));
        (all,right)
    }
}

/// The memory of a directory and the right to free it.
#[cfg(verus_keep_ghost)]
pub tracked struct Open {
    tracked cell:PointsTo<Frame>,
    tracked right:Dealloc,
}
#[cfg(verus_keep_ghost)]
impl Open {
    spec fn at(self)->*mut Frame {self.cell.ptr()}
    spec fn wf(self)->bool {self.cell.is_init() && self.at()@.addr!=0 && heap::frees(self.right,self.at(),48)}
}
impl Frame {
    /// The path has room at `pos`, and the pattern has `n` characters.
    pub open spec fn fits(self,n:int)->bool {self.pos<MAX && self.tail<=n}
}
/// The directories from the first one to the innermost one.
pub struct Stack {
    top:*mut Frame,
    #[allow(dead_code)]
    held:Tracked<Map<int,Open>>,
    #[allow(dead_code)]
    depth:Ghost<int>,
}
impl Stack {
    spec fn frame(self,i:int)->*mut Frame {if 0<i {self.held@[i-1].at()} else {null_mut()}}
    /// Each one fits a pattern of `n` characters.
    pub closed spec fn wf(self,n:int)->bool {
        &&& 0<=self.depth@
        &&& forall|i:int| 0<=i<self.depth@ ==> self.held@.dom().contains(i) && (#[trigger] self.held@[i]).wf()
            && self.held@[i].cell.value().prev==self.frame(i) && self.held@[i].cell.value().fits(n)
        &&& self.top==self.frame(self.depth@)
    }
    pub closed spec fn depth(self)->int {self.depth@}
    #[inline(always)]
    pub fn new(Ghost(n):Ghost<int>)->(r:Self)
        ensures r.wf(n),r.depth()==0
    {Self{top:null_mut(),held:Tracked(Map::tracked_empty()),depth:Ghost(0)}}
    #[inline(always)]
    pub fn empty(&self,Ghost(n):Ghost<int>)->(r:bool)
        requires self.wf(n)
        ensures r==(self.depth()==0),self.depth()>=0
    {
        assert(self.depth@>0 ==> self.held@[self.depth@-1].wf());
        self.top.addr()==0
    }
    /// Open one more. If there is no memory it is closed.
    pub fn push(&mut self,dir:Dir,component:Pattern,tail:usize,pos:usize,errno:i32,Ghost(n):Ghost<int>)->(r:bool)
        requires old(self).wf(n),pos<MAX,tail<=n
        ensures final(self).wf(n),final(self).depth()==old(self).depth()+r as int
    {
        let (p,Tracked(memory))=heap::fresh::<Frame>();
        if p.addr()==0 {
            component.free();
            dir.close();
            return false;
        }
        let tracked (mut cell,right)=memory.tracked_unwrap();
        ptr_mut_write(p,Tracked(&mut cell),Frame{prev:self.top,dir,component,tail,pos,errno});
        let ghost before=*self;
        self.top=p;
        proof {
            self.held.borrow_mut().tracked_insert(before.depth@,Open{cell,right});
            self.depth@=before.depth@+1;
            assert forall|i:int| 0<=i<self.depth@ implies self.held@.dom().contains(i) && (#[trigger] self.held@[i]).wf()
                && self.held@[i].cell.value().prev==self.frame(i) && self.held@[i].cell.value().fits(n) by {
                if i<before.depth@ {
                    assert(before.held@[i].wf());
                    if i>0 {assert(before.held@[i-1].wf());}
                }
            }
        }
        true
    }
    /// The innermost one.
    #[inline(always)]
    pub fn top(&mut self,Ghost(n):Ghost<int>)->(r:&mut Frame)
        requires old(self).wf(n),old(self).depth()>0
        ensures r.fits(n),final(self).depth()==old(self).depth(),
            final(r).fits(n) && final(r).prev==r.prev ==> final(self).wf(n)
    {
        let ghost i=self.depth@-1;
        assert(self.held@[i].wf());
        ptr_mut_ref(self.top,Tracked(&mut self.held.borrow_mut().tracked_borrow_mut(i).cell))
    }
    /// Close the innermost one. Returns what errno was.
    pub fn pop(&mut self,Ghost(n):Ghost<int>)->(r:i32)
        requires old(self).wf(n),old(self).depth()>0
        ensures final(self).wf(n),final(self).depth()==old(self).depth()-1
    {
        broadcast use {vstd::raw_ptr::group_raw_ptr_axioms,vstd::set_lib::range_set_properties};
        let ghost before=*self;
        assert(self.held@[self.depth@-1].wf());
        assert(self.depth@>1 ==> self.held@[self.depth@-2].wf());
        let tracked mut one=self.held.borrow_mut().tracked_remove(self.depth@-1);
        let p=self.top;
        let frame=ptr_mut_read(p,Tracked(&mut one.cell));
        self.top=frame.prev;
        proof {
            self.depth@=before.depth@-1;
            assert forall|i:int| 0<=i<self.depth@ implies self.held@.dom().contains(i) && (#[trigger] self.held@[i]).wf()
                && self.held@[i].cell.value().prev==self.frame(i) && self.held@[i].cell.value().fits(n) by {
                assert(before.held@[i].wf());
            }
        }
        let tracked Open{cell,right}=one;
        // SAFETY: this is the whole block with its right, and it has no value any more.
        unsafe {heap::release(p,Ghost(48),Tracked(cell.into_raw()),Tracked(right));}
        frame.dir.close();
        frame.component.free();
        frame.errno
    }
}
}
