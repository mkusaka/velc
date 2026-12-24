//! Dynamic module registration is append-only. The executable, when
//! present, owns module one. Each other slot describes a distinct TLS
//! template whose mapping and byte operations cross the platform boundary.
use vstd::prelude::*;
verus! {
pub(super) const MAX_ID:usize=33;
pub(super) const MAX_IMAGE:usize=536870912;
pub(super) const MAX_ALIGN:usize=2097152;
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

#[inline(always)]
pub(super) fn next(last:usize)->(r:usize)
    ensures (r==0)==(last>=MAX_ID),
            r!=0 ==> 1<=r<=MAX_ID && r as int==last as int+1
{if last>=MAX_ID {0} else {last+1}}

#[inline(always)]
pub(super) fn dynamic(first:bool,id:usize,last:usize)->(r:bool)
    ensures r==(id<=MAX_ID && 0<id<=last && (!first || id!=1))
{id>0 && id<=MAX_ID && id<=last && (!first || id!=1)}

#[inline(always)]
pub(super) fn address(start:usize,offset:usize,limit:usize)->(r:usize)
    ensures (r!=0)==(start>0 && offset<limit && start as int+offset<=usize::MAX),
            r!=0 ==> r as int==start as int+offset && start<=r && (r as int)<start as int+limit
{
    if start==0 || offset>=limit || start>usize::MAX-offset {0} else {start+offset}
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
#[allow(clippy::manual_is_multiple_of)]
pub(super) fn offset(dtv:usize,id:usize)->(r:usize)
    ensures r!=0 ==> {
        &&& id<=MAX_ID && dtv>0
        &&& r as int==dtv as int+id as int*8
        &&& r as int+8<=dtv as int+272<=usize::MAX
        &&& r%8==0
    }
{
    if dtv==0 || dtv%8!=0 || dtv>usize::MAX-272 || id>MAX_ID {0} else {dtv+id*8}
}

#[inline(always)]
pub(super) fn reclaim(image:usize,base:usize,bytes:usize,len:usize)->(r:bool)
    ensures r ==> base>0 && image as int>=base as int+HEADER &&
            image as int+bytes<=base as int+len<=usize::MAX
{
    base>0 && len>=HEADER && base<=usize::MAX-len && image>=base+HEADER &&
        image<=base+len && bytes<=base+len-image
}

#[inline(always)]
pub(super) fn select(success:bool,chosen:usize,observed:usize)->(r:(usize,bool))
    ensures r.0==if success {chosen} else {observed},
            r.1==(!success && chosen!=observed)
{
    if success {(chosen,false)} else {(observed,chosen!=observed)}
}
}
