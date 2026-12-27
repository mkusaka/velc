//! The template of a module that is loaded after startup, and the place of a
//! thread's copy in a mapping of its own.
use vstd::prelude::*;
verus! {
// Nothing larger has room in an address space of 48 bits.
pub(super) const MAX_IMAGE:usize=usize::MAX/65536;
pub(super) const MAX_ALIGN:usize=usize::MAX/65536;
pub(super) const HEADER:usize=16;
#[derive(Copy,Clone)]
pub(super) struct Definition {
    pub source:usize,pub files:usize,pub memory:usize,pub align:usize,pub mapping:usize
}
impl Definition {
    pub(super) open spec fn valid(self)->bool {
        &&& self.source>0 && self.files<=self.memory && 0<self.memory<=MAX_IMAGE
        &&& self.source as int+self.files<=usize::MAX
        &&& self.align>=1 && self.align<=MAX_ALIGN
        &&& self.align & ((self.align-1) as usize)==0
        &&& self.mapping as int==HEADER as int+self.memory as int+self.align as int-1
        &&& self.mapping<=isize::MAX
    }
}

pub(super) fn define(source:usize,files:usize,memory:usize,alignment:usize)->(r:Option<Definition>)
    ensures r.is_some() ==> {
        let d=r.unwrap();
        &&& d.valid() && d.source==source && d.files==files && d.memory==memory
        &&& d.align==if alignment==0 {1usize} else {alignment}
    }
{
    let align=if alignment==0 {1} else {alignment};
    if source==0 || memory==0 || memory>MAX_IMAGE || files>memory ||
       source>usize::MAX-files || align>MAX_ALIGN || (align & (align-1))!=0 {return None;}
    Some(Definition{source, files, memory,align,mapping:HEADER+memory+align-1})
}

// The first two words immediately preceding the image retain the exact
// private mapping for teardown. The source may have a nonzero residue.
// The destination's residue must match it, not necessarily equal zero.
#[allow(clippy::manual_is_multiple_of)]
pub(super) fn place(base:usize,d:Definition)->(r:usize)
    requires d.valid()
    ensures r!=0 ==> {
        &&& base>0 && base as int+HEADER<=r
        &&& r as int+ d.memory<=base as int+d.mapping<=usize::MAX
        &&& r%d.align==d.source%d.align
        &&& (r as int)<base as int+HEADER+d.align
        &&& r as int+d.files<=r as int+d.memory
    }
{
    if d.align==0 || base==0 || base>usize::MAX-d.mapping {return 0;}
    let start=base+HEADER;
    let residue=start%d.align;
    let target=d.source%d.align;
    let delta=if target>=residue {target-residue} else {d.align-(residue-target)};
    let chosen=start+delta;
    if chosen%d.align!=target {return 0;}
    chosen
}

#[inline(always)]
pub(super) fn reclaim(image:usize,base:usize,bytes:usize,len:usize)->(r:bool)
    ensures r ==> base>0 && image as int>=base as int+HEADER &&
            image as int+bytes<=base as int+len<=usize::MAX
{
    base>0 && len>=HEADER && base<=usize::MAX-len && image>=base+HEADER &&
        image<=base+len && bytes<=base+len-image
}
}
