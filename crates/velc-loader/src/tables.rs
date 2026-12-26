//! Eager-only dynamic metadata. Offsets, sizes and strides refer to the
//! associated image; metadata spans must be read-only before relocation.
#[cfg(verus_keep_ghost)]
use super::binding::first_name;
use super::binding::name_at;
use super::layout::*;
#[cfg(verus_keep_ghost)]
use super::state::cstring;
use super::state::text;
use vstd::prelude::*;
verus! {
const HASH:usize=4;
const STRTAB:usize=5;
const SYMTAB:usize=6;
const STRSZ:usize=10;

struct Tags {
    values:[usize;34],
    seen:[bool;34],
    needed:[usize;9],
    count:usize,
}

#[inline(always)]
fn slot(k:usize)->(r:Option<usize>)
    ensures
        r.is_some()==>((1<=k<=14 || k==16 || k==20 || k==21 || (23<=k<=30) || k==30 ||
                       k==0x6ffffef5 || k==0x6ffffff9 || k==0x6ffffffb)
                   && r.unwrap()<34),
        r.is_some() && k<32 ==> r.unwrap()==k,
        r.is_some() ==> k!=15 && k!=17 && k!=18 && k!=19 && k!=22 &&
                       k!=32 && k!=33 && k!=35 && k!=36 && k!=37
{
    match k {
        1..=14|16|20|21|23..=30=>Some(k),
        0x6ffffef5=>Some(31),
        0x6ffffff9=>Some(32),
        0x6ffffffb=>Some(33),
        _=>None
    }
}

#[allow(clippy::question_mark)]
fn scan(block:Span)->(r:Option<Tags>)
    requires block.valid(),block.cells()
    ensures r.is_some() ==> r.unwrap().count<=9
{
    let mut t=Tags{values:[0;34],seen:[false;34],needed:[0;9],count:0};
    let mut at=block.lo;
    while at<block.hi
        invariant block.valid(),block.cells(),block.lo<=at<=block.hi,t.count<=9
        decreases block.hi-at
    {
        if block.hi-at<16 {return None;}
        let d=unsafe {dynamic(block,at)};
        if d.tag==0 {return Some(t);}
        let Some(k)=slot(d.tag) else {return None;};
        if k==1 {
            if t.count>=9 {return None;}
            t.needed[t.count]=d.val;t.count+=1;
        } else if t.seen[k] {return None;}
        t.seen[k]=true;
        t.values[k]=d.val;
        at+=16;
    }
    None
}

#[allow(clippy::manual_is_multiple_of)]
fn profile(t:&Tags, app:bool,plugin:bool)->(r:bool)
    ensures
        r && !plugin && !app ==> t.count==0,
        r && app ==> (1<=t.count<=9) && (t.count>1)==t.seen[29],
        r ==> t.values[11]==24 && t.values[8]%24==0 && t.values[2]%24==0,
        r ==> t.values[27]%8==0 && t.values[28]%8==0,
        r ==> t.values[32] as int*24<=t.values[8],
        r && app ==> (t.values[30]==8 && t.values[33]==0x08000001) ||
                         (!t.seen[30] && t.values[33]==0x08000000),
        r ==> t.seen[4] || ((app || plugin) && t.seen[31]),
        r && !app && !plugin ==> t.values[30]==8 && t.values[33]==1,
        r && t.seen[23] ==> (app || plugin) && t.values[20]==7,
        r ==> (!t.seen[14] || plugin) && (!t.seen[16] || plugin),
        r && plugin ==> !app && ((t.seen[16] && ((t.values[30]==10 && t.values[33]==1) || (t.values[30]==2 && !t.seen[33]))) ||
                         (!t.seen[16] && ((t.values[30]==8 && t.values[33]==1) || (!t.seen[30] && !t.seen[33])))),
{
    let a=&t.values;
    let s=&t.seen;
    !(app && plugin || (!plugin && (s[14] || if app {(t.count==0 || t.count>9) || (t.count>1)!=s[29]} else {t.count!=0 || s[29]})) || (s[16] && !plugin) || a[16]!=0 || a[11]!=24 ||
        (!s[4] && ((!app && !plugin) || !s[31])) || !s[5] || !s[6] || !s[10] || a[10]==0 ||
        (app && !((a[30]==8 && a[33]==0x08000001) || (!s[30] && a[33]==0x08000000))) ||
        (plugin && !s[16] && !((a[30]==8 && a[33]==1) || (!s[30] && !s[33]))) ||
        (plugin && s[16] && !((a[30]==10 && a[33]==1) || (a[30]==2 && !s[33]))) ||
        (!app && !plugin && (a[30]!=8 || a[33]!=1 || s[23] || s[25] || s[26])) ||
        s[7]!=s[8] || (s[7] && a[9]!=24) || a[8]%24!=0 || a[32]>a[8]/24 ||
        s[23]!=s[2] || s[23]!=s[20] || (s[23] && a[20]!=7) || a[2]%24!=0 ||
        s[25]!=s[27] || s[26]!=s[28] || a[27]%8!=0 || a[28]%8!=0)
}

fn optional(base:usize,w:Span,off:usize,bytes:usize)->(r:Option<Span>)
    ensures
        r.is_some() ==> r.unwrap().right@==w.right@,
        r.is_some() ==> (bytes==0 && off==0 && r.unwrap().lo==0 && r.unwrap().hi==0) ||
            (bytes>0 && off>0 && w.inside(r.unwrap()) &&
             r.unwrap().lo as int==base as int+off && r.unwrap().hi as int==base as int+off+bytes)
{
    if off==0 && bytes==0 {return Some(Span::empty(w.right));}
    let value=Span::at(base,off,bytes,w.right);
    if off==0 || !w.contains(value) {return None;}
    Some(value)
}

fn routine(image:Image,off:usize)->(r:Option<usize>)
    ensures
        r.is_some() && off==0 ==> r.unwrap()==0,
        r.is_some() && off!=0 ==> image.text.permits(r.unwrap(),1) && r.unwrap() as int==image.base as int+off
{
    if off==0 {return Some(0);}
    let function=Span::at(image.base,off,1,image.text.right);
    if !image.text.contains(function) {return None;}
    Some(function.lo)
}

#[derive(Copy,Clone)]
pub struct Module {
    pub image:Image,
    pub names:Span, pub symbols:Span,
    pub chains:Span, pub buckets:Span, pub count:usize,
    pub rela:Span, pub plt:Span, pub relatives:usize,
    pub initial:Span, pub finalizers:Span,
    pub init_fn:usize, pub fini_fn:usize,
    pub soname:usize, pub needs_libc:bool,pub symbolic:bool,
    pub local_dependency:usize, pub direct:[usize;8], pub direct_count:usize,
}

/// A string of a table starts at an address and ends in the table.
pub open spec fn string_at(table:Span,p:usize)->bool {
    exists|end:int| #[trigger] first_name(table,p as int,end)
}

impl Module {
    /// The names that the table of the dynamic section gives.
    pub open spec fn named(self)->bool {
        &&& self.soname==0 || string_at(self.names,self.soname)
        &&& self.direct_count<=8 && (self.local_dependency==0)==(self.direct_count==0)
        &&& self.direct_count>0 ==> self.local_dependency==self.direct[0]
        &&& forall|i:int| 0<=i<self.direct_count ==> string_at(self.names,#[trigger] self.direct[i])
    }
    /// The string at an address in the string table.
    pub fn string(&self,p:usize)->(r:&'static [u8])
        requires self.tables_valid(),string_at(self.names,p)
        ensures cstring(r@)
    {
        let ghost end=choose|end:int| #[trigger] first_name(self.names,p as int,end);
        let right=self.names.right;
        text(p,right,Ghost(end as usize))
    }
    pub open spec fn sysv(self)->bool {
        &&& self.image.ro.inside(self.chains)
        &&& self.image.ro.inside(self.buckets)
        &&& self.chains.hi as int-self.chains.lo==4*self.count as int
        &&& (self.buckets.hi-self.buckets.lo)%4==0
    }
    pub open spec fn tables_valid(self)->bool {
        &&& self.image.valid()
        &&& self.image.ro.inside(self.names)
        &&& self.image.ro.inside(self.symbols)
        &&& 0<self.count<=0xffff_ffff
        &&& self.symbols.hi as int-self.symbols.lo==24*self.count as int
        &&& self.sysv() || (self.buckets.lo==0 && self.buckets.hi==0 &&
                self.chains.lo==0 && self.chains.hi==0)
    }
    pub open spec fn valid(self)->bool {
        &&& self.tables_valid() && self.named()
        &&& (self.rela.lo==0 && self.rela.hi==0) || self.image.ro.inside(self.rela)
        &&& (self.plt.lo==0 && self.plt.hi==0) || self.image.ro.inside(self.plt)
        &&& (self.rela.hi-self.rela.lo)%24==0
        &&& (self.plt.hi-self.plt.lo)%24==0
        &&& self.relatives as int*24<=self.rela.hi-self.rela.lo
        &&& (self.initial.lo==0 && self.initial.hi==0) || self.image.locked.inside(self.initial)
        &&& (self.finalizers.lo==0 && self.finalizers.hi==0) || self.image.locked.inside(self.finalizers)
        &&& (self.initial.hi-self.initial.lo)%8==0
        &&& (self.finalizers.hi-self.finalizers.lo)%8==0
        &&& self.init_fn==0 || self.image.text.permits(self.init_fn,1)
        &&& self.fini_fn==0 || self.image.text.permits(self.fini_fn,1)
    }
}

// GNU ld emits adjacent .dynsym and .dynstr tables in this native profile.
// Applications do not supply the provider's definition lookup table: their
// indexed imports use exactly this symbol extent. Validate GNU table geometry
// independently; a Bloom filter hit is never relied upon for binding.
#[allow(clippy::manual_is_multiple_of)]
fn gnu_size(ro:Span,base:usize,off:usize,sym:usize,strings:usize)->(r:Option<usize>)
    requires ro.fixed()
    ensures r.is_some() ==> 0<r.unwrap()<=0xffff_ffff &&
        r.unwrap()<=usize::MAX/24 && sym as int+24*r.unwrap() as int==strings
{
    if off==0 || sym==0 || strings<=sym || (strings-sym)%24!=0 {return None;}
    let count=(strings-sym)/24;
    if count==0 || count>0xffff_ffff || count>usize::MAX/24 {return None;}
    let header=Span::at(base,off,16,ro.right);
    let symbols=Span::at(base,sym,24*count,ro.right);
    if !ro.contains(header) || !ro.contains(symbols) {return None;}
    let nb=unsafe {number(header,header.lo)} as usize;
    let first=unsafe {number(header,header.lo+4)} as usize;
    let bloom=unsafe {number(header,header.lo+8)} as usize;
    let shift=unsafe {number(header,header.lo+12)};
    if nb==0 || nb>usize::MAX/4 || first==0 || first>count ||
       bloom==0 || bloom>usize::MAX/8 || (bloom&(bloom-1))!=0 || shift>=32 {return None;}
    let mask=Span::at(header.hi,0,bloom*8,ro.right);
    let buckets=Span::at(mask.hi,0,nb*4,ro.right);
    if !ro.contains(mask) || !ro.contains(buckets) || buckets.hi>symbols.lo {return None;}
    let mut max=0usize;
    let mut pos=buckets.lo;
    while pos<buckets.hi
        invariant buckets.valid(), buckets.fixed(), buckets.lo<=pos<=buckets.hi, max==0 || first<=max<count,
                  0<count<=0xffff_ffff,count<=usize::MAX/24,sym as int+24*count as int==strings
        decreases buckets.hi-pos
    {
        if buckets.hi-pos<4 {return None;}
        let start=unsafe {number(buckets,pos)} as usize;
        if start!=0 && (start<first || start>=count) {return None;}
        if start>max {max=start;}
        pos+=4;
    }
    // GNU ld also emits an all-empty table for imports-only applications.
    if max==0 {
        if first!=1 && first!=count {return None;}
        return Some(count);
    }
    let chains=Span::at(buckets.hi,0,(count-first)*4,ro.right);
    if !ro.contains(chains) || chains.hi>symbols.lo {return None;}
    let mut cell=chains.lo+(max-first)*4;
    while cell<chains.hi
        invariant chains.valid(), chains.fixed(), chains.lo<=cell<=chains.hi,
                  0<count<=0xffff_ffff,count<=usize::MAX/24,sym as int+24*count as int==strings
        decreases chains.hi-cell
    {
        if chains.hi-cell<4 {return None;}
        let word=unsafe {number(chains,cell)};
        if (word&1)!=0 {
            if chains.hi-cell!=4 {return None;}
            return Some(count);
        }
        cell+=4;
    }
    None
}


#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn file_byte(b:u8)->(r:bool)
    ensures r==(b==45 || b==46 || b==95 || 48<=b<=57 || 65<=b<=90 || 97<=b<=122)
{b==45 || b==46 || b==95 || 48<=b&&b<=57 || 65<=b&&b<=90 || 97<=b&&b<=122}

#[allow(clippy::question_mark)]
fn dependency_name(names:Span, off:usize)->(r:Option<usize>)
    requires names.fixed()
    ensures r.is_some() ==> string_at(names,r.unwrap()) && r.unwrap() as int==names.lo as int+off
{
    if off>u32::MAX as usize {return None;}
    let Some(n)=name_at(names,off as u32) else {return None;};
    let w=n.text;
    if w.hi-w.lo<3 || w.hi-w.lo>255 {return None;}
    let mut pos=w.lo;
    while pos<w.hi
        invariant names.fixed(),n.valid(names),w==n.text,w.lo as int==names.lo as int+off,
          w.lo<=pos<=w.hi,3<=w.hi-w.lo<=255,
          forall|p:usize| w.lo<=p<pos ==> #[trigger] names.byte(p)==45 || names.byte(p)==46 ||
             names.byte(p)==95 || 48<=names.byte(p)<=57 || 65<=names.byte(p)<=90 || 97<=names.byte(p)<=122
        decreases w.hi-pos
    {
        let b=unsafe {octet(names,pos)};
        if !file_byte(b) {return None;}
        pos+=1;
    }
    assert(first_name(names,w.lo as int,w.hi as int));
    Some(w.lo)
}

fn exact_string(names:Span, off:usize, word:u64)->(r:bool)
    requires names.fixed()
    ensures r ==> forall|j:usize| j<8 ==> names.permits((names.lo+off+j) as usize,1) &&
            #[trigger] names.byte((names.lo+off+j) as usize)==((word>>((j*8) as u32)) as u8)
{
    let wanted=Span::at(names.lo,off,8,names.right);
    if !names.contains(wanted) {return false;}
    let mut j=0usize;
    while j<8
        invariant names.fixed(), names.inside(wanted), wanted.lo as int==names.lo as int+off,
                  wanted.hi as int==wanted.lo as int+8, j<=8,
                  forall|k:usize| k<j ==> #[trigger] names.byte((names.lo+off+k) as usize)==((word>>((k*8) as u32)) as u8)
        decreases 8-j
    {
        let expected=(word>>((j*8) as u32)) as u8;
        if unsafe {octet(names,wanted.lo+j)}!=expected {return false;}
        j+=1;
    }
    true
}

#[allow(clippy::question_mark)]
pub fn metadata(image:Image,app:bool,plugin:bool)->(r:Option<Module>)
    requires image.valid()
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().image==image
{
    let Some(t)=scan(image.dynamic) else {return None;};
    if !profile(&t,app,plugin) {return None;}
    let a=&t.values;
    let ro=image.ro;
    let base=image.base;
    let names=Span::at(base,a[STRTAB],a[STRSZ],ro.right);
    if !ro.contains(names) {return None;}
    let mut local_dependency=0usize;
    let mut needs_libc=false;let mut direct=[0usize;8];let mut direct_count=0usize;
    let mut i=0usize;
    while i<t.count
        invariant names.fixed(),t.count<=9,i<=t.count,direct_count<=8, (local_dependency==0)==(direct_count==0),
            direct_count>0 ==> local_dependency==direct[0],
            forall|k:int| 0<=k<direct_count ==> string_at(names,#[trigger] direct[k])
        decreases t.count-i
    {
        let Some(operand)=t.needed.get(i) else {return None;};let off=*operand;
        if exact_string(names,off,0x006f732e6362696cu64) {
            if needs_libc {return None;}
            needs_libc=true;
        } else {
            if (!plugin && !app) || direct_count>=8 {return None;}
            let Some(name)=dependency_name(names,off) else {return None;};
            if name==0 {return None;}
            if direct_count==0 {local_dependency=name;}
            direct[direct_count]=name;direct_count+=1;
        }
        i+=1;
    }
    if app && !needs_libc {return None;}
    // Limit library search to the referring object's sibling directory.
    // Exact "$ORIGIN end", no additional search directories.
    if (!t.seen[29] && local_dependency!=0) ||
       (t.seen[29] && !exact_string(names,a[29],0x004e494749524f24u64)) {
        return None;
    }
    let soname=if t.seen[14] {
        if a[14]>u32::MAX as usize {return None;}
        let Some(n)=name_at(names,a[14] as u32) else {return None;};
        assert(first_name(names,n.text.lo as int,n.text.hi as int));
        n.text.lo
    } else {0};
    let (count,buckets,chains)=if t.seen[HASH] {
        let prefix=Span::at(base,a[HASH],8,ro.right);
        if a[HASH]==0 || !ro.contains(prefix) {return None;}
        let nb=unsafe {number(ro,prefix.lo)} as usize;
        let n=unsafe {number(ro,prefix.lo+4)} as usize;
        if nb==0 || n==0 || nb>usize::MAX/4 || n>usize::MAX/24 {return None;}
        let b=Span::at(prefix.hi,0,4*nb,ro.right);
        let c=Span::at(b.hi,0,4*n,ro.right);
        if !ro.contains(b) || !ro.contains(c) {return None;}
        (n,b,c)
    } else {
        let Some(n)=gnu_size(ro,base,a[31],a[SYMTAB],a[STRTAB]) else {return None;};
        (n,Span::empty(ro.right),Span::empty(ro.right))
    };
    let symbols=Span::at(base,a[SYMTAB],24*count,ro.right);
    if !ro.contains(symbols) {return None;}
    let Some(rela)=optional(base,ro,a[7],a[8]) else {return None;};
    let Some(plt)=optional(base,ro,a[23],a[2]) else {return None;};
    let Some(initial)=optional(base,image.locked,a[25],a[27]) else {return None;};
    let Some(finalizers)=optional(base,image.locked,a[26],a[28]) else {return None;};
    let Some(init_fn)=routine(image,a[12]) else {return None;};
    let Some(fini_fn)=routine(image,a[13]) else {return None;};
    let m=Module{image,names,symbols,chains,buckets,count,rela,plt,relatives:a[32],
                initial,finalizers,init_fn,fini_fn,soname,needs_libc,symbolic:t.seen[16],local_dependency,direct,direct_count};
    assert(m.tables_valid());
    assert((m.rela.hi-m.rela.lo)%24==0);
    assert((m.plt.hi-m.plt.lo)%24==0);
    assert(m.relatives as int*24<=m.rela.hi-m.rela.lo);
    assert((m.initial.hi-m.initial.lo)%8==0);
    assert((m.finalizers.hi-m.finalizers.lo)%8==0);
    assert(m.valid());
    Some(m)
}
}
