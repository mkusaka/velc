//! Bounded SysV ELF-hash lookup. Binding uses exact byte equality; the
//! linker's hash and chain content are not trusted to terminate a search.
use super::layout::*;
#[cfg(verus_keep_ghost)]
use super::space::Space;
use super::tables::Module;
use vstd::prelude::*;
verus! {

#[derive(Copy,Clone)]
pub struct Name{ pub text:Span, pub hash:u32 }
impl Name {
    pub open spec fn valid(self,table:Span)->bool {
        &&& table.inside(self.text)
        &&& self.text.hi<table.hi
        &&& table.byte(self.text.hi)==0
        &&& forall|p:usize| self.text.lo<=p<self.text.hi ==> #[trigger] table.byte(p)!=0
    }
}

// A witness for the bytes actually consumed by name_at. This models the
// existing SysV calculation only; no symbol-table search policy trusts it.
pub open spec fn elf_hash_step(hash:u32,ch:u8)->u32 {
    let val=(((hash<<4u32) as int + ch as int)%4294967296) as u32;
    let high=val & 0xf0000000u32;
    (val^(high>>24u32)) & 0x0fffffffu32
}

pub open spec fn elf_name_hash(s:Space,start:usize,end:usize)->u32
    decreases end as int-start as int
{
    if end<=start { 0u32 }
    else { elf_hash_step(elf_name_hash(s,start,(end-1) as usize),s.byte((end-1) as usize)) }
}

#[inline(always)]
fn step(hash:u32,ch:u8)->(r:u32)
    ensures r<0x10000000 && r==elf_hash_step(hash,ch)
{
    let val=(hash<<4).wrapping_add(ch as u32);
    let high=val & 0xf0000000u32;
    let result=(val^(high>>24u32))&0x0fffffffu32;
    assert(result<0x10000000u32) by(bit_vector)
        requires result==(val^(high>>24u32))&0x0fffffffu32;
    result
}

pub open spec fn first_name(table:Span, start:int, end:int)->bool {
    &&& table.valid()
    &&& table.lo<=start<end<table.hi
    &&& table.byte(end as usize)==0
    &&& forall|p:usize| start<=p<end ==> #[trigger] table.byte(p)!=0
}

pub open spec fn has_name(table:Span,offset:u32)->bool {
    exists|end:int| #[trigger] first_name(table,table.lo as int+offset,end)
}

proof fn first_zero(s:Space,start:usize,last:usize)->(end:usize)
    requires start<=last, s.byte(last)==0
    ensures start<=end<=last, s.byte(end)==0,
        forall|p:usize| start<=p<end ==> #[trigger] s.byte(p)!=0
    decreases last-start
{
    if s.byte(start)==0 { start }
    else {
        let next=first_zero(s,(start+1) as usize,last);
        assert forall|p:usize| start<=p<next implies #[trigger] s.byte(p)!=0 by {
            if p != start { assert(start+1<=p); }
        };
        next
    }
}

pub fn name_at(table:Span,offset:u32)->(r:Option<Name>)
    requires table.fixed()
    ensures r.is_some() <==> has_name(table,offset),
            r.is_some() ==> r.unwrap().valid(table) &&
                          r.unwrap().text.lo as int==table.lo as int+offset &&
                          r.unwrap().hash==elf_name_hash(*table.right@,r.unwrap().text.lo,r.unwrap().text.hi)
{
    let start=Span::at(table.lo,offset as usize,1,table.right);
    if !table.contains(start) {
        assert forall|end:int| !#[trigger] first_name(table,table.lo as int+offset,end) by {
            if first_name(table,table.lo as int+offset,end) { assert(start.valid()); }
        };
        return None;
    }
    let mut hash=0u32;
    let mut at=start.lo;
    while at<table.hi
        invariant table.fixed(), table.inside(start), start.lo<=at<=table.hi,
                  start.lo as int==table.lo as int+offset,
                  hash==elf_name_hash(*table.right@,start.lo,at),
                  forall|p:usize| start.lo<=p<at ==> #[trigger] table.byte(p)!=0
        decreases table.hi-at
    {
        let b=unsafe {octet(table,at)};
        if b==0 {
            if at==start.lo {
                assert forall|end:int| !#[trigger] first_name(table,table.lo as int+offset,end) by {
                    if first_name(table,table.lo as int+offset,end) { assert(table.byte(start.lo)!=0); }
                };
                return None;
            }
            assert(first_name(table,table.lo as int+offset,at as int));
            return Some(Name{text:Span{lo:start.lo,hi:at,right:table.right},hash});
        }
        hash=step(hash,b);
        at+=1;
    }
    assert forall|end:int| !#[trigger] first_name(table,table.lo as int+offset,end) by {
        if first_name(table,table.lo as int+offset,end) { assert(table.byte(end as usize)!=0); }
    };
    None
}

pub open spec fn same_bytes(a:Span,b:Span)->bool {
    &&& a.hi-a.lo==b.hi-b.lo
    &&& forall|i:usize| (i as int)<a.hi-a.lo ==>
        #[trigger] a.byte((a.lo+i) as usize)==b.byte((b.lo+i) as usize)
}

// Byte-identical names get the same hash even in separate mapped DSOs.
proof fn hash_of_same_bytes(a:Span,b:Span)
    requires a.lo<=a.hi,b.lo<=b.hi,same_bytes(a,b)
    ensures elf_name_hash(*a.right@,a.lo,a.hi)==elf_name_hash(*b.right@,b.lo,b.hi)
    decreases a.hi as int-a.lo as int
{
    if a.lo<a.hi {
        let n=a.hi as int-a.lo-1;
        let q=Span{lo:a.lo,hi:(a.hi-1) as usize,right:a.right};
        let r=Span{lo:b.lo,hi:(b.hi-1) as usize,right:b.right};
        assert(a.byte((a.lo+n) as usize)==b.byte((b.lo+n) as usize));
        assert forall|i:usize| (i as int)<q.hi-q.lo implies
            #[trigger] q.byte((q.lo+i) as usize)==r.byte((r.lo+i) as usize) by {
            assert(a.byte((a.lo+i) as usize)==b.byte((b.lo+i) as usize));
        };
        assert(same_bytes(q,r));
        hash_of_same_bytes(q,r);
    }
}

enum Probe { Invalid, Miss, Exact }

pub open spec fn first_matches(table:Span,offset:u32,q:Span)->bool {
    let start=table.lo as int+offset;
    let end=start+q.hi as int-q.lo;
    &&& first_name(table,start,end)
    &&& same_bytes(Span{lo:start as usize,hi:end as usize,right:table.right},q)
}

// If the read-only string table ends in NUL, any in-range, nonempty
// entry has a first terminator. A mismatching prefix therefore need not
// scan to that terminator or hash the rest of the name.
#[inline(always)]
fn name_probe(table:Span,offset:u32,q:Span)->(r:Probe)
    requires table.valid(),q.valid(),table.fixed(),q.fixed(),table.byte((table.hi-1) as usize)==0
    ensures
        matches!(r,Probe::Invalid) <==> !has_name(table,offset),
        matches!(r,Probe::Exact) <==> first_matches(table,offset,q),
{
    let start=Span::at(table.lo,offset as usize,1,table.right);
    if !table.contains(start) {
        assert forall|end:int| !#[trigger] first_name(table,table.lo as int+offset,end) by {
            if first_name(table,table.lo as int+offset,end) { assert(start.valid()); }
        };
        return Probe::Invalid;
    }
    if unsafe {octet(table,start.lo)}==0 {
        assert forall|end:int| !#[trigger] first_name(table,table.lo as int+offset,end) by {
            if first_name(table,table.lo as int+offset,end) { assert(table.byte(start.lo)!=0); }
        };
        return Probe::Invalid;
    }
    proof {
        let end=first_zero(*table.right@,start.lo, (table.hi-1) as usize);
        assert(first_name(table,table.lo as int+offset,end as int));
    }
    let len=q.hi-q.lo;
    if len>=table.hi-start.lo { return Probe::Miss; }
    // The query can only match if its candidate's expected terminator is
    // in bounds and NUL. Many misses then need no prefix reads at all.
    let end=start.lo+len;
    let terminated=unsafe {octet(table,end)}==0;
    if !terminated { return Probe::Miss; }
    let mut i=0usize;
    while i<len
        invariant q.valid(),q.fixed(),table.fixed(),table.inside(start),len==q.hi-q.lo,
            start.lo as int==table.lo as int+offset, has_name(table,offset),
            len<table.hi-start.lo, i<=len,
            end as int==start.lo as int+len, terminated==(table.byte(end)==0),
            forall|j:usize| j<i ==> #[trigger] table.byte((start.lo+j) as usize)!=0
                && table.byte((start.lo+j) as usize)==q.byte((q.lo+j) as usize)
        decreases len-i
    {
        let c=unsafe {octet(table,start.lo+i)};
        if c==0 {
            assert(!first_name(table,start.lo as int,start.lo as int+len));
            return Probe::Miss;
        }
        if c!=unsafe {octet(q,q.lo+i)} {
            proof {
                let there=Span{lo:start.lo,hi:(start.lo+len) as usize,right:table.right};
                assert(there.byte((there.lo+i) as usize)!=q.byte((q.lo+i) as usize));
                assert(!same_bytes(there,q));
            }
            return Probe::Miss;
        }
        i+=1;
    }
    assert forall|p:usize| start.lo<=p<start.lo+len implies #[trigger] table.byte(p)!=0 by {
        let j=(p-start.lo) as usize;
        assert(table.byte((start.lo+j) as usize)!=0);
    };
    proof {
        let there=Span{lo:start.lo,hi:end,right:table.right};
        assert forall|j:usize| (j as int)<there.hi-there.lo implies
            #[trigger] there.byte((there.lo+j) as usize)==q.byte((q.lo+j) as usize) by {
            assert(table.byte((start.lo+j) as usize)==q.byte((q.lo+j) as usize));
        };
        assert(first_name(table,start.lo as int,end as int) && same_bytes(there,q));
    }
    Probe::Exact
}

proof fn first_name_unique(table:Span,start:int,left:int,right:int)
    requires first_name(table,start,left),first_name(table,start,right)
    ensures left==right
{
    if left<right {
        let p=left as usize;
        assert(table.byte(p)==0 && table.byte(p)!=0);
    } else if right<left {
        let p=right as usize;
        assert(table.byte(p)==0 && table.byte(p)!=0);
    }
}

// Bind the probe's classification to any successful legacy name_at result.
// Its hash is deliberately not part of the relation: only the legacy scan
// decides that field, and the caller continues to check it.
proof fn name_probe_legacy(table:Span,offset:u32,q:Span,probe:Probe)
    requires q.valid(),
        matches!(probe,Probe::Invalid) <==> !has_name(table,offset),
        matches!(probe,Probe::Exact) <==> first_matches(table,offset,q),
    ensures forall|n:Name| #[trigger] n.valid(table) && n.text.lo as int==table.lo as int+offset ==> {
        &&& !matches!(probe,Probe::Invalid)
        &&& same_bytes(n.text,q) <==> matches!(probe,Probe::Exact)
        &&& matches!(probe,Probe::Exact) ==>
            n.text.hi as int==n.text.lo as int+q.hi as int-q.lo
    }
{
    assert forall|n:Name| #[trigger] n.valid(table) && n.text.lo as int==table.lo as int+offset implies {
        &&& !matches!(probe,Probe::Invalid)
        &&& same_bytes(n.text,q) <==> matches!(probe,Probe::Exact)
        &&& matches!(probe,Probe::Exact) ==>
            n.text.hi as int==n.text.lo as int+q.hi as int-q.lo
    } by {
        let start=table.lo as int+offset;
        let end=n.text.hi as int;
        let target=start+q.hi as int-q.lo;
        assert(first_name(table,start,end));
        assert(has_name(table,offset));
        if same_bytes(n.text,q) {
            assert(end==target);
            assert(first_matches(table,offset,q));
        }
        if matches!(probe,Probe::Exact) {
            assert(first_name(table,start,target));
            first_name_unique(table,start,end,target);
            assert(same_bytes(n.text,q));
        }
    };
}

fn equal(a:Span,b:Span)->(r:bool)
    requires a.valid(),b.valid(),a.fixed(),b.fixed()
    ensures r==same_bytes(a,b)
{
    let len=a.hi-a.lo;
    if len!=b.hi-b.lo {return false;}
    let mut i=0usize;
    while i<len
        invariant a.valid(),b.valid(),a.fixed(),b.fixed(),a.hi-a.lo==len,b.hi-b.lo==len,i<=len,
                  forall|j:usize| j<i ==> #[trigger] a.byte((a.lo+j) as usize)==b.byte((b.lo+j) as usize)
        decreases len-i
    {
        if unsafe {octet(a,a.lo+i)}!=unsafe {octet(b,b.lo+i)} {
            assert(a.byte((a.lo+i) as usize)!=b.byte((b.lo+i) as usize));
            return false;
        }
        i+=1;
    }
    true
}

#[inline(always)]
pub fn fetch(m:&Module,index:usize)->(r:Option<Sym>)
    requires m.tables_valid()
    ensures r.is_some() <==> 0<index<m.count,
            r.is_some() ==> r.unwrap()==elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize)
{
    if index==0 || index>=m.count {return None;}
    Some(symbol(m.symbols,m.symbols.lo+index*24))
}

fn table_pos(w:Span,index:usize)->(r:Option<usize>)
    ensures
        r.is_some() ==> w.permits(r.unwrap(),4) && r.unwrap() as int==w.lo as int+4*index as int
{
    if index>usize::MAX/4 {return None;}
    let cell=Span::at(w.lo,index*4,4,w.right);
    if w.contains(cell) {Some(cell.lo)} else {None}
}

#[inline(always)]
fn public(info:u8,other:u8)->(r:bool)
    ensures r <==> ((info>=16 && info<=18)||(info>=32 && info<=34)) && other==0
{
    matches!(info,16|17|18|32|33|34) && other==0
}

// Protected real function definitions are still visible to outside lookups,
// and may be referenced by another image. Deliberately
// do not extend this rule to TLS, IFUNC, data/COPY or unspecified ELF types.
#[inline(always)]
fn protected_code(info:u8,other:u8,ndx:u16)->(r:bool)
    ensures r==((info==18u8 || info==34u8) && other==3u8 && 0<ndx<0xff00)
{ (info==18 || info==34) && other==3 && ndx!=0 && ndx<0xff00 }

pub open spec fn eligible_export(s:Sym)->bool {
    (0<s.ndx<0xff00 && ((16<=s.info<=18)||(32<=s.info<=34)) && s.other==0)
    || ((s.info==18 || s.info==34) && s.other==3 && 0<s.ndx<0xff00)
}

#[inline(always)]
fn exported_definition(s:&Sym)->(r:bool)
    ensures r==eligible_export(*s)
{ (s.ndx!=0 && s.ndx<0xff00 && public(s.info,s.other)) || protected_code(s.info,s.other,s.ndx) }

// This filter knows only the ordinary linear scan's immutable metadata.
// It cannot select a definition or reorder a search; its only useful answer
// to a caller is a certified negative.
type FilterBits = [u64;32];

pub open spec fn filter_positions(hash:u32)->(u32,u32) {
    let a=((hash as int*0x9e3779b1)%4294967296) as u32;
    let h=hash^(hash>>15u32);
    let b=((h as int*0x85ebca6b)%4294967296) as u32;
    (a>>21u32,b>>21u32)
}

#[inline(always)]
fn filter_positions_exec(hash:u32)->(p:(u32,u32))
    ensures p==filter_positions(hash),p.0<2048,p.1<2048
{
    let a=hash.wrapping_mul(0x9e3779b1);
    let b=(hash^(hash>>15)).wrapping_mul(0x85ebca6b);
    let p=(a>>21,b>>21);
    assert((a>>21u32)<2048u32 && (b>>21u32)<2048u32) by(bit_vector);
    p
}

pub open spec fn filter_bit(bits:Seq<u64>,pos:u32)->bool {
    (bits[pos as int/64] >> (pos%64)) & 1u64 != 0
}

pub open spec fn filter_hash(bits:Seq<u64>,hash:u32)->bool {
    let p=filter_positions(hash);
    filter_bit(bits,p.0) && filter_bit(bits,p.1)
}

#[inline(always)]
fn filter_bit_exec(bits:&FilterBits,pos:u32)->(set:bool)
    requires pos<2048
    ensures set==filter_bit(bits@,pos)
{
    (bits[(pos/64) as usize]>>(pos%64))&1!=0
}

#[inline(always)]
fn mark_filter_bit(bits:&mut FilterBits,pos:u32)
    requires pos<2048
    ensures filter_bit(final(bits)@,pos),
        forall|k:u32| k<2048 && #[trigger] filter_bit(old(bits)@,k) ==> filter_bit(final(bits)@,k)
{
    let idx=(pos/64) as usize;
    let bit=pos%64;
    let old_word=bits[idx];
    let updated=old_word|(1u64<<bit);
    bits[idx]=updated;
    proof {
        assert((updated>>bit)&1u64==1u64) by(bit_vector)
            requires bit<64,updated==old_word|(1u64<<bit);
        assert forall|k:u32| k<2048 && #[trigger] filter_bit(old(bits)@,k)
            implies filter_bit(bits@,k) by {
            let j=k as int/64;
            if j==idx {
                let off=k%64;
                assert((updated>>off)&1u64 != 0) by(bit_vector)
                    requires (old_word>>off)&1u64 != 0,bit<64,off<64,
                        updated==old_word|(1u64<<bit);
            }
        };
    }
}

#[inline(always)]
fn insert_filter_hash(bits:&mut FilterBits,hash:u32)
    ensures filter_hash(final(bits)@,hash),
        forall|k:u32| k<2048 && #[trigger] filter_bit(old(bits)@,k) ==> filter_bit(final(bits)@,k)
{
    let (a,b)=filter_positions_exec(hash);
    mark_filter_bit(bits,a);
    let ghost middle=bits@;
    mark_filter_bit(bits,b);
    assert(filter_bit(bits@,a));
    assert forall|k:u32| k<2048 && #[trigger] filter_bit(old(bits)@,k)
        implies filter_bit(bits@,k) by { assert(filter_bit(middle,k)); };
}

pub open spec fn filter_slot(bits:Seq<u64>,symbols:Span,names:Span,index:usize)->bool {
    let sym=elf_symbol(*symbols.right@,(symbols.lo as int+24*index) as usize);
    let start=names.lo as int+sym.name;
    eligible_export(sym) ==> exists|end:int| {
        &&& #[trigger] first_name(names,start,end)
        &&& filter_hash(bits,elf_name_hash(*names.right@,start as usize,end as usize))
    }
}

proof fn filter_slot_grows(old:Seq<u64>,next:Seq<u64>,symbols:Span,names:Span,index:usize)
    requires filter_slot(old,symbols,names,index),
        forall|k:u32| k<2048 && #[trigger] filter_bit(old,k) ==> filter_bit(next,k)
    ensures filter_slot(next,symbols,names,index)
{
    let sym=elf_symbol(*symbols.right@,(symbols.lo as int+24*index) as usize);
    if eligible_export(sym) {
        let start=names.lo as int+sym.name;
        let end=choose|end:int| #[trigger] first_name(names,start,end)
            && filter_hash(old,elf_name_hash(*names.right@,start as usize,end as usize));
        let hash=elf_name_hash(*names.right@,start as usize,end as usize);
        let (a,b)=filter_positions(hash);
        let p=((hash as int*0x9e3779b1)%4294967296) as u32;
        let h=hash^(hash>>15u32);
        let q=((h as int*0x85ebca6b)%4294967296) as u32;
        assert((p>>21u32)<2048u32 && (q>>21u32)<2048u32) by(bit_vector);
        assert(filter_bit(next,a) && filter_bit(next,b));
        assert(filter_hash(next,hash));
    }
}

/// A summary of the module at one place of the group that is searched.
#[allow(dead_code)] // The ghost field.
pub struct StartupFilter {
    bits:FilterBits,
    place:usize,
    of:Ghost<Module>,
}

impl StartupFilter {
    pub closed spec fn has_hash(&self,hash:u32)->bool {
        filter_hash(self.bits@,hash)
    }

    pub closed spec fn valid(&self)->bool {
        &&& self.of@.tables_valid()
        &&& forall|i:usize| 0<i<self.of@.count ==> #[trigger] filter_slot(self.bits@,self.of@.symbols,self.of@.names,i)
    }

    pub closed spec fn place(&self)->usize { self.place }

    pub closed spec fn matches_module(&self,m:&Module)->bool { self.of@==*m }

    /// The group has the module at the place that the summary names.
    pub open spec fn among(&self,group:&[Module])->bool {
        self.valid() && self.place()<group.len() && self.matches_module(&group[self.place() as int])
    }

    #[inline(always)]
    pub fn applies_to(&self,place:usize)->(yes:bool)
        ensures yes==(self.place()==place)
    { self.place==place }

    #[inline(always)]
    pub fn may(&self,hash:u32)->(maybe:bool)
        ensures maybe==self.has_hash(hash)
    {
        let (a,b)=filter_positions_exec(hash);
        filter_bit_exec(&self.bits,a) && filter_bit_exec(&self.bits,b)
    }

    pub proof fn admitted_name(&self,m:&Module,index:usize)
        requires self.valid(),self.matches_module(m),0<index<m.count,
                 eligible_export(elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize)),
        ensures has_name(m.names,elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize).name)
    {
        assert(filter_slot(self.bits@,m.symbols,m.names,index));
    }

    pub proof fn covers_name(&self,m:&Module,index:usize,n:Name)
        requires self.valid(),self.matches_module(m),0<index<m.count,
            eligible_export(elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize)),
            n.valid(m.names),
            n.text.lo as int==m.names.lo as int+elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize).name,
            n.hash==elf_name_hash(*n.text.right@,n.text.lo,n.text.hi),
        ensures self.has_hash(n.hash)
    {
        let sym=elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize);
        let start=m.names.lo as int+sym.name;
        assert(filter_slot(self.bits@,m.symbols,m.names,index));
        let end=choose|end:int| #[trigger] first_name(m.names,start,end)
            && filter_hash(self.bits@,elf_name_hash(*m.names.right@,start as usize,end as usize));
        assert(first_name(m.names,start,n.text.hi as int));
        first_name_unique(m.names,start,n.text.hi as int,end);
    }
}

#[inline(always)]
fn filter_budget(remaining:usize,bytes:usize)->(next:Option<usize>)
    requires remaining<=65536,bytes<=65536
    ensures next.is_some() <==> bytes<=remaining,
            next.is_some() ==> next.unwrap()==remaining-bytes && next.unwrap()<=65536
{
    if bytes<=remaining {Some(remaining-bytes)} else {None}
}

#[allow(clippy::question_mark)]
pub fn build_startup_filter(m:&Module,place:usize)->(r:Option<StartupFilter>)
    requires m.tables_valid()
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().matches_module(m) && r.unwrap().place()==place
{
    // Bound both the longest individual table scan and cumulative name work.
    // A budget failure is a fallback to the unchanged ordered scan.
    if m.count<128 || m.count>4096 || m.names.hi-m.names.lo>65536 {return None;}
    let mut bits=[0u64;32];
    let mut remaining=65536usize;
    let mut index=1usize;
    while index<m.count
        invariant m.tables_valid(),128<=m.count<=4096,1<=index<=m.count,
            m.names.hi-m.names.lo<=65536,remaining<=65536,
            forall|j:usize| 0<j<index ==> #[trigger] filter_slot(bits@,m.symbols,m.names,j)
        decreases m.count-index
    {
        let Some(s)=fetch(m,index) else {return None;};
        let ghost before=bits@;
        if exported_definition(&s) {
            let Some(n)=name_at(m.names,s.name) else {return None;};
            let Some(left)=filter_budget(remaining,n.text.hi-n.text.lo+1) else {return None;};
            remaining=left;
            insert_filter_hash(&mut bits,n.hash);
            proof {
                assert(first_name(m.names,m.names.lo as int+s.name,n.text.hi as int));
                assert(filter_slot(bits@,m.symbols,m.names,index));
                assert forall|j:usize| 0<j<index implies #[trigger] filter_slot(bits@,m.symbols,m.names,j) by {
                    filter_slot_grows(before,bits@,m.symbols,m.names,j);
                };
            }
        } else {
            assert(filter_slot(bits@,m.symbols,m.names,index));
        }
        index+=1;
    }
    Some(StartupFilter{bits,place,of:Ghost(*m)})
}

#[inline(always)]
fn operand(s:&Sym)->(r:bool)
    ensures r==((s.ndx<0xff00 && ((16<=s.info<=18)||(32<=s.info<=34)) && s.other==0)
              || ((s.info==18 || s.info==34) && s.other==3 && 0<s.ndx<0xff00))
{ (s.ndx<0xff00 && public(s.info,s.other)) || protected_code(s.info,s.other,s.ndx) }

// The pinned interpreter still searches its normal global scope for a
// symbol-bearing absolute function-pointer relocation, even when the symbol
// has protected visibility. Direct link-resolved code references are local
// in both policies. The optional ELF-local policy binds such dynamic
// references locally too; it never changes outside symbol lookup.
#[inline(always)]
fn bind_self(s:&Sym,symbolic:bool,elf_local:bool)->(r:bool)
    ensures r==((symbolic && s.ndx!=0) || (elf_local && (s.info==18 || s.info==34) && s.other==3 && 0<s.ndx<0xff00))
{ (symbolic && s.ndx!=0) || (elf_local && protected_code(s.info,s.other,s.ndx)) }

fn resolved(m:&Module,s:&Sym)->(r:Option<usize>)
    ensures r.is_some() ==> r.unwrap() as int==m.image.base as int+s.value &&
                    (m.image.ro.permits(r.unwrap(),1)||m.image.text.permits(r.unwrap(),1)||
                     m.image.constants.permits(r.unwrap(),1)||m.image.data.permits(r.unwrap(),1)),
            r.is_some() && (s.info & 15)==2 ==> m.image.text.permits(r.unwrap(),if s.size==0 {1usize} else {s.size})
{
    let n=if s.size==0 {1usize} else {s.size};
    let w=Span::at(m.image.base,s.value,n,m.image.ro.right);
    if w.lo==0 || !m.image.owns(w.lo,n) || (s.info&15==2 && !m.image.text.has(w.lo,n)) {
        return None;
    }
    Some(w.lo)
}

// Reject cycles and bad indices even if the linker-provided chain is damaged.
#[allow(clippy::question_mark)]
fn lookup(m:&Module,n:Name)->(r:Option<usize>)
    requires m.tables_valid(), n.text.valid(),n.text.fixed()
    ensures r.is_some() && r.unwrap()!=0 ==>
           (m.image.ro.permits(r.unwrap(),1)||m.image.text.permits(r.unwrap(),1)||
           m.image.constants.permits(r.unwrap(),1)||m.image.data.permits(r.unwrap(),1)) &&
           n.hash==elf_name_hash(*n.text.right@,n.text.lo,n.text.hi)
{
    let nb=(m.buckets.hi-m.buckets.lo)/4;
    if nb==0 {return None;}
    let Some(p)=table_pos(m.buckets,(n.hash as usize)%nb) else {return None;};
    let mut index=unsafe {number(m.buckets,p)} as usize;
    let mut left=m.count;
    while index!=0
        invariant m.tables_valid(),n.text.valid(),n.text.fixed()
        decreases left
    {
        if left==0 {return None;}
        let Some(s)=fetch(m,index) else {return None;};
        if exported_definition(&s) {
            let Some(name)=name_at(m.names,s.name) else {return None;};
            if n.hash==name.hash && equal(n.text,name.text) {
                proof { hash_of_same_bytes(n.text,name.text); }
                return resolved(m,&s);
            }
        }
        let Some(next)=table_pos(m.chains,index) else {return None;};
        index=unsafe {number(m.chains,next)} as usize;
        left-=1;
    }
    Some(0)
}

#[allow(clippy::question_mark)]
pub fn bind(app:&Module,library:&Module,index:usize)->(r:Option<usize>)
    requires app.tables_valid(),library.tables_valid()
    ensures r.is_some() ==> 0<index<app.count
{
    let Some(s)=fetch(app,index) else {return None;};
    if !operand(&s) {return None;}
    if s.ndx!=0 {return resolved(app,&s);}
    let Some(name)=name_at(app.names,s.name) else {return None;};
    let Some(value)=lookup(library,name) else {return None;};
    if value==0 && s.info<32 {return None;}
    Some(value)
}
}

verus! {
// A single $ORIGIN dependency is admitted only when the putative provider and
// the dependent image have no common public definition. Then their relative
// DT_NEEDED order cannot alter any unshadowed binding made by this runtime.
#[allow(clippy::question_mark)]
// Only the exact lifecycle spellings qualify; callers still reject ambiguity
// when any actual relocation needs lookup across the two owners.
fn lifecycle_kind(a:u8,b:u8,c:u8,d:u8,e:u8)->(r:u8)
    ensures r==if (a,b,c,d,e)==(95u8,105u8,110u8,105u8,116u8) {1u8}
        else if (a,b,c,d,e)==(95u8,102u8,105u8,110u8,105u8) {2u8} else {0u8},
{
    if (a,b,c,d,e)==(95,105,110,105,116) {1}
    else if (a,b,c,d,e)==(95,102,105,110,105) {2} else {0}
}
fn lifecycle_shape(info:u8, other:u8, ndx:u16, weak:bool)->(r:bool)
    ensures r==((info==(if weak {34u8}else{18u8})) && other==0 && 0<ndx<0xff00),
{
    info==(if weak {34}else{18}) && other==0 && 0<ndx && ndx<0xff00
}
fn lifecycle_tags(leaf:usize, own:usize, leaf_value:Option<usize>, owned_lookup:usize)->(r:bool)
    ensures r==(leaf!=0 && own!=0 && owned_lookup==own && leaf_value==Some(leaf)),
{
    leaf!=0 && own!=0 && owned_lookup==own && leaf_value==Some(leaf)
}
fn lifecycle_name(t:Span)->(r:u8)
    requires t.valid(),t.fixed()
    ensures r!=0 ==> t.hi-t.lo==5
{
    if t.hi-t.lo!=5 {return 0;}
    lifecycle_kind(
        unsafe {octet(t,t.lo)},unsafe {octet(t,t.lo+1)},unsafe {octet(t,t.lo+2)},
        unsafe {octet(t,t.lo+3)},unsafe {octet(t,t.lo+4)},
    )
}
fn startup_lifecycle_duplicate(leaf:&Module,lib:&Module,s:&Sym,n:Name,hit:usize)->bool
    requires leaf.tables_valid(), lib.tables_valid(), n.text.valid(),n.text.fixed()
{
    if !lifecycle_shape(s.info,s.other,s.ndx,false) {return false;}
    let kind=lifecycle_name(n.text);
    if kind==0 {return false;}
    let tag=if kind==1 {leaf.init_fn}else{leaf.fini_fn};
    let own=if kind==1 {lib.init_fn}else{lib.fini_fn};
    if !lifecycle_tags(tag,own,resolved(leaf,s),hit) {return false;}
    let mut found=false;
    let mut i=1usize;
    while i<lib.count
        invariant lib.tables_valid(), n.text.valid(),n.text.fixed(), 1<=i
        decreases lib.count-i
    {
        let Some(k)=fetch(lib,i) else {return false;};
        if exported_definition(&k) {
            let Some(name)=name_at(lib.names,k.name) else {return false;};
            if name.hash==n.hash && equal(name.text,n.text) {
                if found || !lifecycle_shape(k.info,k.other,k.ndx,true) || resolved(lib,&k)!=Some(own) {return false;}
                found=true;
            }
        }
        i+=1;
    }
    found
}
pub fn disjoint_definitions(leaf:&Module,lib:&Module)->(r:bool)
    requires leaf.tables_valid(),lib.tables_valid()
{
    let mut id=1usize;
    while id<leaf.count
        invariant leaf.tables_valid(),lib.tables_valid(),1<=id
        decreases leaf.count-id
    {
        let Some(s)=fetch(leaf,id) else {return false;};
        if exported_definition(&s) {
            let Some(n)=name_at(leaf.names,s.name) else {return false;};
            match lookup(lib,n) {
                Some(0)=>{},
                Some(hit) if startup_lifecycle_duplicate(leaf,lib,&s,n,hit)=>{},
                _=>return false,
            }
        }
        id+=1;
    }
    true
}
// Startup admits unique default strong TLS names, and keeps the private
// local/hidden cases. Protected or weak TLS does not enter this profile.
pub open spec fn startup_tls_admitted(info:u8,other:u8,ndx:u16)->bool {
    (info%16)!=6 || (info==22 && other==0)
        || (ndx!=0 && (info==6 || (info==22 && (other==1 || other==2))))
}
fn startup_tls_symbol(info:u8,other:u8,ndx:u16)->(r:bool)
    ensures r==startup_tls_admitted(info,other,ndx)
{ info%16!=6 || (info==22 && other==0)
        || (ndx!=0 && (info==6 || (info==22 && (other==1 || other==2)))) }

#[allow(clippy::question_mark)]
pub fn startup_tls_profile(m:&Module)->(ok:bool)
    requires m.tables_valid()
    ensures ok <==> forall|j:usize| 0<j<m.count ==> {
        let row=#[trigger] elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*j) as usize);
        startup_tls_admitted(row.info,row.other,row.ndx)
    }
{
    let mut i=1usize;
    while i<m.count invariant m.tables_valid(),i>=1,
        forall|j:usize| 0<j<i ==> {
            let row=#[trigger] elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*j) as usize);
            startup_tls_admitted(row.info,row.other,row.ndx)
        }
        decreases m.count-i {
        let Some(s)=fetch(m,i) else {return false;};
        if !startup_tls_symbol(s.info,s.other,s.ndx) {return false;}
        i+=1;
    }true
}

#[allow(clippy::manual_is_multiple_of)]
fn conflicting_definition(s:&Sym)->(r:bool)
    ensures r==(s.ndx!=0 && (s.info/16==1 || s.info/16==2 || s.info/16==10)
            && (s.other%4==0 || s.other%4==3))
{
    s.ndx!=0 && (s.info/16==1 || s.info/16==2 || s.info/16==10)
            && (s.other%4==0 || s.other%4==3)
}

// A successful TLS binding has an actual ELF row, not just an arbitrary
// in-bounds offset. Both the offset and extent refer to the owning TLS block.
pub open spec fn startup_tls_row(m:Module,text:Span,slot:usize,offset:usize)->bool {
    let row=elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*slot) as usize);
    &&& 0<slot<m.count
    &&& row.info==22 && row.other==0 && 0<row.ndx<0xff00
    &&& first_matches(m.names,row.name,text)
    &&& offset==row.value && offset<m.image.tls.memory
    &&& offset as int+row.size<=m.image.tls.memory
}
pub open spec fn startup_tls_supply(m:Module,text:Span,offset:usize)->bool {
    exists|slot:usize| #[trigger] startup_tls_row(m,text,slot,offset)
}

// Scan the actual bounded symbol table: a matching ordinary definition,
// weak/protected TLS, or duplicate (including within one DSO) is a blocker,
// not a silently skipped supply. Root and libc are blockers-only.
#[allow(clippy::question_mark)]
fn tls_candidate(m:&Module,q:Name,allow:bool)->(r:Option<Option<(Ghost<Name>,usize)>>)
    requires m.tables_valid(),q.text.valid(),q.text.fixed()
    ensures r.is_some() && r.unwrap().is_some() ==> {
        let (n,off)=r.unwrap().unwrap();
        &&& allow && n@.valid(m.names) && off<m.image.tls.memory
        &&& same_bytes(q.text,n@.text)
        &&& startup_tls_supply(*m,q.text,off)
    }
{
    let mut id=1usize;
    let mut found=None;
    while id<m.count
        invariant m.tables_valid(),q.text.valid(),q.text.fixed(),id>=1,
            found.is_some() ==> {
                let (n,off):(Ghost<Name>,usize)=found.unwrap();
                allow && n@.valid(m.names) && off<m.image.tls.memory && same_bytes(q.text,n@.text)
                && startup_tls_supply(*m,q.text,off)
            }
        decreases m.count-id
    {
        let Some(s)=fetch(m,id) else {return None;};
        if conflicting_definition(&s) {
            let Some(n)=name_at(m.names,s.name) else {return None;};
            if n.hash==q.hash && equal(n.text,q.text) {
                if !allow || found.is_some() || s.info!=22 || s.other!=0
                    || !tls_definition(&s,m.image.tls.memory) {return None;}
                proof {
                    assert(first_name(m.names,n.text.lo as int,n.text.hi as int));
                    assert(first_matches(m.names,s.name,q.text));
                    assert(startup_tls_row(*m,q.text,id,s.value));
                    assert(startup_tls_supply(*m,q.text,s.value));
                }
                found=Some((Ghost(n),s.value));
            }
        }
        id+=1;
    }
    Some(found)
}

#[allow(clippy::question_mark)]
pub fn startup_tls_find(m:&Module,s:&Sym,root:&Module,lib:&Module,deps:&[Module],ids:&[usize;8])
    ->(r:Option<(usize,usize,usize)>)
    requires m.tables_valid(),root.tables_valid(),lib.tables_valid(),
        forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid()
    ensures r.is_some() ==> {
        let (id,offset,size)=r.unwrap();
        &&& s.info==22 && s.other==0 && 0<id<=33 && offset<size
        &&& exists|j:int,q:Name| 0<=j<deps.len() && j<8 && #[trigger] ids[j]==id
            && deps[j].image.tls.memory==size && #[trigger] q.valid(m.names)
            && q.text.lo as int==m.names.lo as int+s.name
            && startup_tls_supply(deps[j],q.text,offset)
    }
{
    if s.info!=22 || s.other!=0 || deps.len()>8 {return None;}
    let Some(q)=name_at(m.names,s.name) else {return None;};
    if !matches!(tls_candidate(root,q,false),Some(None))
        || !matches!(tls_candidate(lib,q,false),Some(None)) {return None;}
    let mut i=0usize;
    let mut result=None;
    while i<deps.len() && i<8
        invariant i<=deps.len()<=8, m.tables_valid(), q.valid(m.names), q.text.lo as int==m.names.lo as int+s.name,
            forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            result.is_some() ==> {
                let (id,offset,size):(usize,usize,usize)=result.unwrap();
                &&& 0<id<=33 && offset<size
                &&& exists|j:int| 0<=j<i && j<8 && #[trigger] ids[j]==id
                    && deps[j].image.tls.memory==size && startup_tls_supply(deps[j],q.text,offset)
            }
        decreases deps.len()-i
    {
        let Some(candidate)=tls_candidate(&deps[i],q,true) else {return None;};
        if let Some((_,offset))=candidate {
            let id=ids[i];
            if id==0 || id>33 || result.is_some() {return None;}
            let size=deps[i].image.tls.memory;
            assert(exists|j:int| 0<=j<i as int+1 && j<8 && #[trigger] ids[j]==id
                    && deps[j].image.tls.memory==size && startup_tls_supply(deps[j],q.text,offset)) by {let j=i as int;};
            result=Some((id,offset,size));
        }
        i+=1;
    }
    proof {
        if let Some((id,offset,size))=result {
            let j=choose|j:int| 0<=j<i && j<8 && #[trigger] ids[j]==id &&
                deps[j].image.tls.memory==size && startup_tls_supply(deps[j],q.text,offset);
            assert(exists|j:int,name:Name| 0<=j<deps.len() && j<8 && #[trigger] ids[j]==id
                && deps[j].image.tls.memory==size && #[trigger] name.valid(m.names)
                && name.text.lo as int==m.names.lo as int+s.name
                && startup_tls_supply(deps[j],name.text,offset)) by { let name=q; };
        }
    }
    result
}

// This startup profile rejects ambiguous definitions in two unrelated objects.
pub fn unique_supply(a:usize,b:usize,weak:bool)->(r:Option<usize>)
    ensures r.is_some() == ((a==0 || b==0) && (a>0 || b>0 || weak)),
        r.is_some() && a>0 ==> r.unwrap()==a,
        r.is_some() && b>0 ==> r.unwrap()==b,
        r.is_some() && a==0 && b==0 ==> r.unwrap()==0
{if a!=0 && b!=0 {None} else if a!=0 {Some(a)} else if b!=0 || weak {Some(b)} else {None} }
// Basenames form a single chain. In this profile the ELF global
// search order is executable, then each newly loaded DSO in breadth-first
// order. Libc is disjoint from every DSO, so its DT_NEEDED position is
// immaterial. Multiple definitions *between* DSOs must pick the first.
pub fn prior_value(existing:usize,next:usize)->(r:usize)
    ensures r==if existing!=0 {existing}else{next},
        r!=0 <==> existing!=0 || next!=0,
{if existing==0 {next}else{existing}}

pub open spec fn contains_address(m:Module, a:usize)->bool {
    m.image.ro.permits(a,1) || m.image.text.permits(a,1) || m.image.constants.permits(a,1) || m.image.data.permits(a,1)
}
#[allow(clippy::question_mark)]
fn global_startup(n:Name,lib:&Module,deps:&[Module],weak:bool,filter:Option<&StartupFilter>)->(r:Option<usize>)
    requires n.text.valid(),n.text.fixed(),lib.tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            filter.is_some() ==> filter.unwrap().among(deps)
    ensures r.is_some() && r.unwrap()!=0 ==> contains_address(*lib,r.unwrap())
        || exists|j:int| 0<=j<deps.len() && #[trigger] contains_address(deps[j],r.unwrap())
{
    let Some(a)=lookup(lib,n) else{return None;};
    let mut chosen=0usize;let mut at=0usize;
    while at<deps.len() && chosen==0 invariant n.text.valid(),n.text.fixed(),at<=deps.len(),
        filter.is_some() ==> filter.unwrap().among(deps),
        chosen!=0 ==> exists|j:int|0<=j<at && #[trigger] contains_address(deps[j],chosen),
        forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid()
        decreases deps.len()-at
    {
        if let Some(hit)=exported_startup_with(&deps[at],at,n,filter) {
            chosen=prior_value(chosen,hit.1);
            assert(contains_address(deps[at as int],chosen));
        }
        at+=1;
    }
    unique_supply(a,chosen,weak)
}
#[allow(clippy::question_mark)]
pub fn bind_startup(app:&Module,lib:&Module,deps:&[Module],id:usize,filter:Option<&StartupFilter>)->(r:Option<usize>)
    requires app.tables_valid(),lib.tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            filter.is_some() ==> filter.unwrap().among(deps)
    ensures r.is_some() ==> 0<id<app.count
{
    let Some(s)=fetch(app,id) else{return None;};
    if !operand(&s) {return None;}
    if s.ndx!=0 {return resolved(app,&s);}
    let Some(n)=name_at(app.names,s.name) else{return None;};
    global_startup(n,lib,deps,s.info>=32,filter)
}
#[allow(clippy::question_mark)]
pub fn bind_startup_component(m:&Module,app:&Module,lib:&Module,deps:&[Module],id:usize,filter:Option<&StartupFilter>)->(r:Option<usize>)
    requires m.tables_valid(),app.tables_valid(),lib.tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            filter.is_some() ==> filter.unwrap().among(deps)
    ensures r.is_some() ==> 0<id<m.count
{
    let Some(s)=fetch(m,id) else{return None;};
    if !operand(&s) {return None;}
    if bind_self(&s,m.symbolic,cfg!(velc_protected_local)) {return resolved(m,&s);}
    let Some(n)=name_at(m.names,s.name) else{return None;};
    if let Some(v)=exported(app,n) {return Some(v.1);}
    global_startup(n,lib,deps,s.info>=32,filter)
}
#[derive(Copy,Clone)]
pub struct Address {pub name:usize,pub start:usize,pub len:usize}
pub open spec fn covers(x:Address,target:usize,strings:Span)->bool {
    &&& strings.permits(x.name,1)
    &&& x.start>0 && x.start<=target
    &&& target==x.start || target as int-x.start<x.len
}

#[allow(clippy::collapsible_if)]
pub fn location(m:&Module,target:usize)->(r:Option<Address>)
    requires m.tables_valid()
    ensures r.is_some() ==> covers(r.unwrap(),target,m.names)
{
    let mut best=None::<Address>;
    let mut current=1usize;
    while current<m.count
        invariant
            m.tables_valid(),
            best.is_some() ==> covers(best.unwrap(),target,m.names)
        decreases m.count-current
    {
        if current>usize::MAX/24 {return None;}
        let cell=Span::at(m.symbols.lo,current*24,24,m.symbols.right);
        if !m.symbols.contains(cell) {return None;}
        let s=symbol(m.symbols,cell.lo);
        if exported_definition(&s) {
            if let Some(start)=resolved(m,&s) {
                if start!=0 && start<=target && (target==start || target-start<s.size) &&
                   (best.is_none() || start>best.unwrap().start ||
                    (start==best.unwrap().start && s.size<best.unwrap().len)) {
                    if let Some(n)=name_at(m.names,s.name) {
                        best=Some(Address{name:n.text.lo,start,len:s.size});
                        if start==target {return best;}
                    }
                }
            }
        }
        current+=1;
    }
    best
}
}

verus! {
#[derive(Copy,Clone)]
pub struct Object { pub name:Name, pub memory:Span }

impl Object {
    pub open spec fn valid(self,m:Module)->bool {
        &&& self.name.valid(m.names)
        &&& m.image.data.inside(self.memory)
        &&& self.memory.hi<=m.image.dynamic.lo || m.image.dynamic.hi<=self.memory.lo
    }
}

pub open spec fn copy_object_row(s:Sym)->bool {
    (s.info==17 || s.info==33) && s.other==0 && 0<s.ndx<0xff00 && s.size!=0
}

#[inline(always)]
fn object_symbol(s:&Sym)->(r:bool)
    ensures r==copy_object_row(*s)
{
    (s.info==17 || s.info==33) && s.other==0 && s.ndx!=0 && s.ndx<0xff00 && s.size!=0
}

#[allow(clippy::question_mark)]
fn object_value(m:&Module,s:&Sym,n:Name)->(r:Option<Object>)
    requires n.valid(m.names)
    ensures r.is_some() ==> {
        let x=r.unwrap();
        &&& x.valid(*m)
        &&& x.name==n
        &&& x.memory.lo as int==m.image.base as int+s.value
        &&& x.memory.hi as int==m.image.base as int+s.value+s.size
    }
{
    let w=Span::at(m.image.base,s.value,s.size,m.image.data.right);
    if !m.image.data.contains(w) ||
        (w.hi>m.image.dynamic.lo && w.lo<m.image.dynamic.hi) {return None;}
    Some(Object {name:n,memory:w})
}

// Keep the owner row all the way through the checked COPY path. A
// permitted range alone cannot show it is the named C object's extent.
pub open spec fn object_slot(m:Module,id:usize,x:Object)->bool {
    let row=elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*id) as usize);
    &&& 0<id<m.count
    &&& copy_object_row(row)
    &&& x.valid(m)
    &&& x.name.text.lo as int==m.names.lo as int+row.name
    &&& x.name.hash==elf_name_hash(*x.name.text.right@,x.name.text.lo,x.name.text.hi)
    &&& x.memory.lo as int==m.image.base as int+row.value
    &&& x.memory.hi as int==m.image.base as int+row.value+row.size
}

#[allow(clippy::question_mark)]
pub fn object(m:&Module,id:usize)->(r:Option<Object>)
    requires m.tables_valid()
    ensures r.is_some() ==> object_slot(*m,id,r.unwrap())
{
    let Some(s)=fetch(m,id) else {return None;};
    if !object_symbol(&s) {return None;}
    let Some(n)=name_at(m.names,s.name) else {return None;};
    object_value(m,&s,n)
}

// The main executable has no lookup obligation on the provider's SysV hash.
// Search only its visible ELF objects. Do not infer a match from hashes alone.
// Outer None means corrupt candidate; inner None means no definition.
#[allow(clippy::question_mark)]
pub fn related(m:&Module,n:Name)->(r:Option<Option<Object>>)
    requires m.tables_valid(), n.text.valid(),n.text.fixed()
    ensures r.is_some() && r.unwrap().is_some() ==> {
        let x=r.unwrap().unwrap();
        x.valid(*m) && same_bytes(n.text,x.name.text)
        && exists|id:usize| #[trigger] object_slot(*m,id,x)
    }
{
    let mut i=1usize;
    while i<m.count
        invariant m.tables_valid(),n.text.valid(),n.text.fixed()
        decreases m.count-i
    {
        let Some(s)=fetch(m,i) else {return None;};
        if object_symbol(&s) {
            let Some(name)=name_at(m.names,s.name) else {return None;};
            if n.hash==name.hash && equal(n.text,name.text) {
                let Some(x)=object_value(m,&s,name) else {return None;};
                proof { assert(object_slot(*m,i,x)); }
                return Some(Some(x));
            }
        }
        i+=1;
    }
    Some(None)
}
}

verus! {
// Shared decision path for an exported application symbol and, later,
// other GNU-hash-only images. Walk the already bounded symbol window;
// no collision can substitute a different byte string.
pub open spec fn matches(r:(Ghost<Name>,usize),m:Module,q:Name)->bool {
    &&& r.0@.valid(m.names)
    &&& same_bytes(q.text,r.0@.text)
    &&& m.image.ro.permits(r.1,1)||m.image.text.permits(r.1,1)||
        m.image.constants.permits(r.1,1)||m.image.data.permits(r.1,1)
}

pub open spec fn answer_slot(m:Module,index:usize,n:Name)->bool {
    let row=elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*index) as usize);
    &&& 0<index<m.count
    &&& eligible_export(row)
    &&& n.valid(m.names)
    &&& n.text.lo as int==m.names.lo as int+row.name
    &&& n.hash==elf_name_hash(*n.text.right@,n.text.lo,n.text.hi)
}

pub open spec fn possible_answer(m:Module,hash:u32)->bool {
    exists|i:usize,n:Name| #[trigger] answer_slot(m,i,n) && n.hash==hash
}

#[allow(clippy::question_mark)]
pub fn exported(m:&Module,q:Name)->(r:Option<(Ghost<Name>,usize)>)
    requires m.tables_valid(), q.text.valid(),q.text.fixed()
    ensures r.is_some() ==> matches(r.unwrap(),*m,q) &&
                             q.hash==elf_name_hash(*q.text.right@,q.text.lo,q.text.hi) &&
                             possible_answer(*m,q.hash)
{
    let tail=m.names.hi-1;
    let terminated=unsafe {octet(m.names,tail)}==0;
    let mut index=1usize;
    while index<m.count
        invariant m.tables_valid(),q.text.valid(),q.text.fixed(),
            tail as int==m.names.hi as int-1, terminated ==> m.names.byte(tail)==0
        decreases m.count-index
    {
        let Some(s)=fetch(m,index) else {return None;};
        if exported_definition(&s) {
            if terminated {
                let probe=name_probe(m.names,s.name,q.text);
                proof { name_probe_legacy(m.names,s.name,q.text,probe); }
                match probe {
                    Probe::Invalid => return None,
                    Probe::Miss => {index+=1;continue;}
                    Probe::Exact => {},
                }
            }
            // Keep hash and resolution policy even on the exact-byte path.
            let Some(n)=name_at(m.names,s.name) else {return None;};
            if n.hash==q.hash && equal(n.text,q.text) {
                proof { hash_of_same_bytes(n.text,q.text); }
                let Some(p)=resolved(m,&s) else {return None;};
                proof {
                    assert(answer_slot(*m,index,n));
                    assert(possible_answer(*m,q.hash));
                }
                return Some((Ghost(n),p));
            }
        }
        index+=1;
    }
    None
}

// A valid applicable filter includes every eligible row, and each of
// those rows has a first NUL name. If such a row is invalid, construction
// returned None and the unchanged name_probe Invalid->stop path is used.
proof fn startup_filter_negative(m:&Module,f:&StartupFilter,hash:u32)
    requires f.valid(),f.matches_module(m),!f.has_hash(hash)
    ensures !possible_answer(*m,hash),
        forall|i:usize| 0<i<m.count &&
            #[trigger] eligible_export(elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*i) as usize))
            ==> has_name(m.names,elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*i) as usize).name)
{
    if possible_answer(*m,hash) {
        let (i,n)=choose|i:usize,n:Name| #[trigger] answer_slot(*m,i,n) && n.hash==hash;
        f.covers_name(m,i,n);
    }
    assert forall|i:usize| 0<i<m.count &&
        #[trigger] eligible_export(elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*i) as usize))
        implies has_name(m.names,elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*i) as usize).name) by {
        f.admitted_name(m,i);
    };
}

#[inline(always)]
fn filter_can_skip(Ghost(m):Ghost<Module>,place:usize,f:&StartupFilter,hash:u32)->(skip:bool)
    requires f.valid(),f.place()==place ==> f.matches_module(&m)
    ensures skip <==> f.place()==place && !f.has_hash(hash),
            skip ==> !possible_answer(m,hash) &&
                forall|i:usize| 0<i<m.count &&
                    #[trigger] eligible_export(elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*i) as usize))
                    ==> has_name(m.names,elf_symbol(*m.symbols.right@,(m.symbols.lo as int+24*i) as usize).name)
{
    if f.applies_to(place) && !f.may(hash) {
        proof { startup_filter_negative(&m,f,hash); }
        return true;
    }
    false
}

#[inline(always)]
fn exported_startup_with(m:&Module,place:usize,q:Name,filter:Option<&StartupFilter>)
    ->(r:Option<(Ghost<Name>,usize)>)
    requires m.tables_valid(),q.text.valid(),q.text.fixed(),
        filter.is_some() ==> filter.unwrap().valid() && (filter.unwrap().place()==place ==> filter.unwrap().matches_module(m))
    ensures r.is_some() ==> matches(r.unwrap(),*m,q) && possible_answer(*m,q.hash)
{
    let skip=if let Some(f)=filter { filter_can_skip(Ghost(*m),place,f,q.hash) } else { false };
    if skip { return None; }
    exported(m,q)
}

#[allow(clippy::question_mark)]
pub fn exported_from(m:&Module,input:Span)->(r:usize)
    requires m.tables_valid(),input.fixed()
    ensures r!=0 ==> m.image.ro.permits(r,1)||m.image.text.permits(r,1)||
           m.image.constants.permits(r,1)||m.image.data.permits(r,1)
{
    let Some(n)=name_at(input,0) else {return 0;};
    if m.buckets.lo!=0 {return lookup(m,n).unwrap_or(0);}
    let Some(v)=exported(m,n) else {return 0;};
    v.1
}
}

verus! {
// The executable takes precedence over global provider symbols, then
// this local object's definitions. Other plugins are not implicit
// dependencies in the single-component profile.
#[allow(clippy::question_mark,clippy::collapsible_if)]
pub fn component_value(m:&Module,root:&Module,lib:&Module,deps:&[Module],id:usize)->(r:Option<usize>)
    requires m.tables_valid(),root.tables_valid(),lib.tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid()
    ensures r.is_some() ==> 0<id<m.count
{
    let Some(s)=fetch(m,id) else {return None;};
    if !operand(&s) {return None;}
    let Some(n)=name_at(m.names,s.name) else{return None;};
    if lifecycle_name(n.text)!=0 && lookup(lib,n)? !=0 {
        if exported(m,n).is_some() {return None;}
        let mut j=0usize;
        while j<deps.len()
            invariant j<=deps.len(), n.text.valid(),n.text.fixed(),
                forall|k:int|0<=k<deps.len() ==> #[trigger] deps[k].tables_valid()
            decreases deps.len()-j
        {
            if exported(&deps[j],n).is_some() {return None;}
            j+=1;
        }
    }
    if bind_self(&s,m.symbolic,cfg!(velc_protected_local)) {return resolved(m,&s);}
    if let Some(v)=exported(root,n) {return Some(v.1);}
    let Some(v)=lookup(lib,n) else {return None;};
    if v!=0 {return Some(v);}
    if s.ndx!=0 {return resolved(m,&s);}
    let mut at=0usize;
    while at<deps.len()
        invariant at<=deps.len(),m.tables_valid(),n.valid(m.names),0<id<m.count,
            forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid()
        decreases deps.len()-at
    {
        if let Some(v)=exported(&deps[at],n) {return Some(v.1);}
        at+=1;
    }
    if s.info<32 {return None;}
    Some(0)
}
}

verus! {
// A TLS symbol's st_value is an offset inside its own module, NOT a
// virtual address to which the link bias should be added.
#[inline(always)]
pub fn tls_definition(s:&Sym,size:usize)->(r:bool)
    ensures r==(
        0<s.ndx<0xff00 && (s.info==22 || s.info==38 || s.info==6)
        && s.value<size && s.value as int+s.size<=size)
{
    s.ndx!=0 && s.ndx<0xff00 && (s.info==22 || s.info==38 || s.info==6)
    && s.value<size && s.size<=size-s.value
}

#[allow(clippy::question_mark)]
pub fn tls_export(m:&Module,input:Span)->(r:Option<(Ghost<Name>,usize)>)
    requires m.tables_valid(),input.fixed()
    ensures r.is_some() ==> {
        let (n,v)=r.unwrap();
        &&& n@.valid(m.names)
        &&& (v as int)<m.image.tls.memory
        &&& exists|other:Name| #[trigger] other.valid(input) && other.text.lo==input.lo &&
                same_bytes(other.text,n@.text)
    }
{
    let Some(q)=name_at(input,0) else {return None;};
    let mut i=1usize;
    while i<m.count
        invariant m.tables_valid(),input.fixed(),q.valid(input),q.text.lo==input.lo
        decreases m.count-i
    {
        let Some(s)=fetch(m,i) else {return None;};
        if (s.info==22 || s.info==38) && s.other==0 && tls_definition(&s,m.image.tls.memory) {
            let Some(n)=name_at(m.names,s.name) else {return None;};
            if n.hash==q.hash && equal(n.text,q.text) {
                proof {assert(exists|other:Name| #[trigger] other.valid(input) && other.text.lo==input.lo &&
                    same_bytes(other.text,n.text)) by {let other=q;}}
                return Some((Ghost(n),s.value));
            }
        }
        i+=1;
    }
    None
}
}
