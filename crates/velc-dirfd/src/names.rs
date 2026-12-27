//! The list of scandir: copies of records, and the array of pointers to them.
#![allow(unused_braces)] // `global` puts them there.
use crate::heap::{self, Block, at};
use core::{
    ffi::c_void,
    ptr::{NonNull, null_mut},
};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_read, ptr_mut_write},
};

unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

verus! {
global size_of usize==8;

/// More entries have no number in the result of scandir.
pub const LIMIT:usize=0x7fffffff;

/// A copy of a record, which only its owner has.
#[repr(transparent)]
#[verifier::external_body]
pub struct Copied(*mut c_void);
global layout Copied is size==8,align==8;
impl Copied {
    /// A copy, if there is memory.
    #[verifier::external_body]
    #[inline(always)]
    pub fn new(record:&[u8])->Option<Self>
    {
        // SAFETY: `malloc` takes every size, and the new block has this one.
        unsafe {
            let p=malloc(record.len());
            if p.is_null() {return None;}
            core::ptr::copy_nonoverlapping(record.as_ptr(),p.cast(),record.len());
            Some(Self(p))
        }
    }
    #[verifier::external_body]
    #[inline(always)]
    pub fn free(self)
    {
        // SAFETY: a block of the allocator, and this was its only owner.
        unsafe {free(self.0)}
    }
}

pub struct Names {
    data:*mut Copied,
    len:usize,
    cap:usize,
    #[allow(dead_code)]
    block:Tracked<Block<Copied>>,
}
impl Names {
    /// The first `len` of `cap` elements have a copy.
    pub closed spec fn wf(self)->bool {
        &&& self.block@.owns(self.data,self.cap as int)
        &&& self.len<=self.cap<=LIMIT
        &&& self.cap==0 ==> self.data@.addr==0
        &&& self.block@.filled(self.len as int)
    }
    #[inline(always)]
    pub fn new()->(r:Self)
        ensures r.wf()
    {
        broadcast use {vstd::set_lib::range_set_properties,vstd::raw_ptr::group_raw_ptr_axioms};
        let tracked block=Block::nothing();
        assert(block.items.dom()=~=Set::<int>::range(0,0));
        let data=null_mut::<Copied>();
        assert(data@.addr==0);
        Self{data,len:0,cap:0,block:Tracked(block)}
    }
    #[inline(always)]
    pub fn count(&self)->(r:usize)
        requires self.wf()
        ensures r<=LIMIT
    {self.len}
    /// Room for as many more and one, as musl does it.
    #[inline(always)]
    fn enlarge(&mut self)->(r:bool)
        requires old(self).wf(),old(self).cap<LIMIT
        ensures final(self).wf(),final(self).len==old(self).len,r ==> final(self).cap>old(self).cap
    {
        broadcast use {vstd::set_lib::range_set_properties,vstd::raw_ptr::group_raw_ptr_axioms};
        let new=if self.cap>(LIMIT-1)/2 {LIMIT} else {2*self.cap+1};
        let ghost before=self.block@;
        let ghost count=self.cap as int;
        // SAFETY: the whole block of this list, or null.
        let (moved,Tracked(rest))=unsafe {heap::resize(self.data,new*8,Ghost(count),Tracked(self.block.borrow_mut()))};
        if moved.addr()==0 {return false;}
        self.data=moved;
        self.cap=new;
        proof {
            heap::aligned(moved@.addr as int,8);
            assert(heap::width::<Copied>()==8);
            assert(new*heap::width::<Copied>()==new*8 && count*heap::width::<Copied>()==count*8
                && (new-count)*heap::width::<Copied>()==new*8-count*8) by (nonlinear_arith)
                requires heap::width::<Copied>()==8;
            let tracked more=heap::elements(rest,moved,count,new as int);
            let ghost added=more;
            self.block.borrow_mut().items.tracked_union_prefer_right(more);
            assert(self.block@.items.dom()=~=Set::<int>::range(0,new as int));
            assert forall|i:int| 0<=i<new implies (#[trigger] self.block@.items[i]).ptr()==heap::place(moved,i) by {
                if i>=count {assert(added.dom().contains(i));}
            }
        }
        true
    }
    /// Append a copy of this record. The result is zero or an error.
    #[inline(always)]
    pub fn push(&mut self,record:&[u8])->(r:i32)
        requires old(self).wf()
        ensures final(self).wf()
    {
        broadcast use vstd::set_lib::range_set_properties;
        if self.len==LIMIT {return 75;}
        if self.len==self.cap&&!self.enlarge() {return 12;}
        let Some(copy)=Copied::new(record) else {return 12;};
        let ghost before=self.block@;
        let ghost i=self.len as int;
        assert(before.items.dom().contains(i));
        assert(before.items[i].ptr()==heap::place(self.data,i));
        let tracked one=self.block.borrow_mut().items.tracked_borrow_mut(i);
        ptr_mut_write(at(self.data,self.len),Tracked(one),copy);
        assert(self.block@.items.dom()=~=before.items.dom());
        self.len+=1;
        0
    }
    /// Free the copies and the array.
    pub fn discard(self)
        requires self.wf()
    {
        broadcast use vstd::set_lib::range_set_properties;
        let mut list=self;
        while list.len>0
            invariant list.wf()
            decreases list.len
        {
            let ghost before=list.block@;
            list.len-=1;
            let ghost i=list.len as int;
            assert(before.items.dom().contains(i));
            assert(before.items[i].ptr()==heap::place(list.data,i));
            let tracked one=list.block.borrow_mut().items.tracked_borrow_mut(i);
            let copy=ptr_mut_read(at(list.data,list.len),Tracked(one));
            assert(list.block@.items.dom()=~=before.items.dom());
            copy.free();
        }
        let Some(data)=NonNull::new(list.data) else {return;};
        // SAFETY: the whole block of this list.
        unsafe {heap::give_back(data,&mut list.cap,Tracked(list.block.borrow_mut()));}
    }
    /// The array for the C caller, or null if there is none.
    #[inline(always)]
    pub fn give(self)->*mut Copied
    {self.data}
}
}
