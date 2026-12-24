//! The items %c, %s and %[: bytes that a set admits, stored as they are or as
//! wide characters. Width and membership concern the bytes.
use super::item::{Item, Source};
use super::{Fail, alloc_extend, alloc_extent, alloc_initial, decode_outcome, errno, observed};
use core::ffi::c_void;
use core::ptr;
use vstd::prelude::*;

const ENOMEM: i32 = 12;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn mbrtowc(dst: *mut i32, src: *const u8, n: usize, state: *mut [u32; 2]) -> usize;
    fn mbsinit(state: *const [u32; 2]) -> i32;
}

verus! {
/// Whether the set text in `at..end` names `c`. A dash between two characters
/// is a range; the upper end belongs to the set even if the range is empty.
pub open spec fn names(f:Seq<u8>,at:int,end:int,c:u8)->bool
    decreases end-at
{
    if at>=end {false}
    else if f[at]==45 && at+1<end {f[at-1]<=c<=f[at+1] || c==f[at+1] || names(f,at+2,end,c)}
    else {c==f[at] || names(f,at+1,end,c)}
}
pub(super) struct Set {inside:[bool;256]}
impl Set {
    pub closed spec fn has(self,c:u8)->bool {self.inside@[c as int]}
    #[inline(always)]
    pub(super) fn contains(&self,c:u8)->(r:bool)
        ensures r==self.has(c)
    {self.inside[c as usize]}
    #[inline(always)]
    fn full(value:bool)->(r:Self)
        ensures forall|c:u8| r.has(c)==value
    {Self{inside:[value;256]}}
    #[inline(always)]
    fn put(&mut self,b:u8,value:bool)
        ensures forall|c:u8| final(self).has(c)==if c==b{value}else{old(self).has(c)}
    {self.inside[b as usize]=value;}
    #[inline(always)]
    pub(super) fn all()->(r:Self)
        ensures forall|c:u8| r.has(c)
    {Self::full(true)}
    /// Everything but the blanks. The set must be `all`.
    #[inline(always)]
    pub(super) fn drop_blanks(&mut self)
        requires forall|c:u8| old(self).has(c)
        ensures forall|c:u8| final(self).has(c)==!(9<=c<=13||c==32)
    {
        self.put(9,false);self.put(10,false);self.put(11,false);
        self.put(12,false);self.put(13,false);self.put(32,false);
    }
    /// Give what the text at `p` names the value `on`. Returns its end.
    #[inline(always)]
    fn name(&mut self,f:&[u8],p:usize,end:usize,on:bool)->(q:usize)
        requires 0<p<end<f@.len()
        ensures p<q<=end,
            forall|c:u8| (#[trigger] final(self).has(c)==on || names(f@,q as int,end as int,c))
                ==(old(self).has(c)==on || names(f@,p as int,end as int,c))
    {
        let b=observed(f,p);
        let ghost before=*self;
        let mut q=p+1;
        if b==45 && q<end {
            let low=observed(f,p-1);
            let high=observed(f,q);
            let mut c=low;
            while c<high
                invariant low<=c,c<=high||c==low,
                    forall|x:u8| #[trigger] self.has(x)==if low<=x<c {on}else{before.has(x)}
                decreases high-c
            {self.put(c,on);c+=1;}
            self.put(high,on);
            q+=1;
        } else {
            self.put(b,on);
        }
        q
    }
    /// Become the set whose text starts at `from`. Returns where that ends.
    pub(super) fn parse(&mut self,f:&[u8],from:usize)->(r:Option<usize>)
        requires from<=f@.len(),f@.len()<usize::MAX
        ensures r.is_some() ==> {
            let invert=from<f@.len() && f@[from as int]==94;
            let first=if invert{from as int+1}else{from as int};
            let end=r.unwrap();
            &&& first<end<f@.len() && f@[end as int]==93
            &&& forall|j:int| first<j<end ==> f@[j]!=93
            &&& forall|c:u8| final(self).has(c)==((c==f@[first] || names(f@,first+1,end as int,c))!=invert)
        }
    {
        let invert=from<f.len() && observed(f,from)==94;
        let first=if invert{from+1}else{from};
        if first>=f.len() {return None;}
        let mut end=first+1;
        while end<f.len() && observed(f,end)!=93
            invariant first<end<=f@.len(),f@.len()<usize::MAX,
                forall|j:int| first<j<end ==> f@[j]!=93
            decreases f@.len()-end
        {end+=1;}
        if end>=f.len() {return None;}
        self.inside=[invert;256];
        self.put(observed(f,first),!invert);
        let mut p=first+1;
        while p<end
            invariant first<p<=end<f@.len(),
                forall|c:u8| ((self.has(c)!=invert) || names(f@,p as int,end as int,c))
                    ==(c==f@[first as int] || names(f@,first+1,end as int,c))
            decreases end-p
        {p=self.name(f,p,end,!invert);}
        Some(end)
    }
}
}

/// Where the units go: nowhere (null), the caller's array, or storage of `cap`
/// units that is freed unless it is published.
struct Room {
    p: *mut u8,
    cap: usize,
    used: usize,
    wide: bool,
}
impl Room {
    /// Make the storage `cap` units long, which is more than before.
    fn resize(&mut self, cap: Option<usize>) -> Result<(), Fail> {
        let bytes = cap.and_then(|n| alloc_extent(n, self.wide)).unwrap_or(0);
        let p = if bytes == 0 {
            errno(ENOMEM);
            ptr::null_mut()
        } else if self.p.is_null() {
            unsafe { malloc(bytes) }
        } else {
            unsafe { realloc(self.p.cast(), bytes) }
        };
        if p.is_null() {
            return Err(Fail::Input);
        }
        self.p = p.cast();
        self.cap = cap.unwrap_or(0);
        Ok(())
    }
    #[inline(always)]
    fn write(&mut self, unit: i32) {
        // SAFETY: the caller's array suits the item; `push` keeps one unit of
        // allocated storage free.
        unsafe {
            if self.wide {
                self.p.cast::<i32>().add(self.used).write(unit);
            } else {
                self.p.add(self.used).write(unit as u8);
            }
        }
    }
    #[inline(always)]
    fn push(&mut self, unit: i32) -> Result<(), Fail> {
        if self.p.is_null() {
            return Ok(());
        }
        self.write(unit);
        self.used += 1;
        if self.used == self.cap {
            self.resize(alloc_extend(self.cap))?;
        }
        Ok(())
    }
}
impl Drop for Room {
    #[inline(always)]
    fn drop(&mut self) {
        if self.cap != 0 {
            unsafe { free(self.p.cast()) };
        }
    }
}

/// Read the open item, which is `width` bytes for %c. `dest` is null, an
/// array, or with `allocate` a slot for the storage.
pub(super) fn field<S: Source>(
    c: &mut Item<S>,
    set: &Set,
    chars: Option<usize>,
    wide: bool,
    allocate: bool,
    dest: *mut u8,
) -> Result<(), Fail> {
    let mut room = Room {
        p: dest,
        cap: 0,
        used: 0,
        wide,
    };
    if allocate {
        room.p = ptr::null_mut();
        room.resize(alloc_initial(chars))?;
    }
    let mut state = [0; 2];
    loop {
        let b = c.get();
        if b < 0 || !set.contains(b as u8) {
            break;
        }
        let mut unit = b;
        if wide {
            match decode_outcome(unsafe { mbrtowc(&mut unit, &(b as u8), 1, &mut state) }) {
                0 => return Err(Fail::Input),
                1 => continue,
                _ => {}
            }
        }
        room.push(unit)?;
    }
    // The byte that ends the item inside of a character stays consumed.
    if wide && unsafe { mbsinit(&state) } == 0 {
        return Err(Fail::Input);
    }
    c.unget();
    if c.count == 0 || chars.is_some_and(|n| n != c.count) {
        return Err(Fail::Match);
    }
    if chars.is_none() && !room.p.is_null() {
        room.write(0);
    }
    if allocate {
        room.cap = 0;
        unsafe { dest.cast::<*mut u8>().write(room.p) };
    }
    Ok(())
}
