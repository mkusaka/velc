//! Native x86-64 RELA. The application has one provider and no lazy
//! binder: unresolvable strong imports and unsupported relocations are errors.
use super::binding::{StartupFilter, bind};
use super::layout::{Image, PAGE, Rela, Span, address, rela};
use super::tables::Module;
use vstd::prelude::*;
verus! {

pub open spec fn slot_owned(m:Image,at:usize)->bool {
    m.data.permits(at,8) && (at as int+8<=m.dynamic.lo || m.dynamic.hi<=at)
}

fn slot(m:Image,off:usize)->(r:Option<usize>)
    ensures
        r.is_some() ==> slot_owned(m,r.unwrap()) &&
                         r.unwrap() as int==m.base as int+off
{
    let w=Span::at(m.base,off,8);
    if !m.data.contains(w) || (w.lo<m.dynamic.hi && m.dynamic.lo<w.hi) {return None;}
    Some(w.lo)
}

fn kind(info:usize,plt:bool,prefix:bool)->(r:Option<(u32,usize)>)
    ensures r.is_some() ==> {
        let op=r.unwrap().0;
        let sym=r.unwrap().1;
        &&& op==1 || op==6 || op==7 || op==8
        &&& (op==8) == (sym==0)
        &&& (op==7) == plt
        &&& prefix ==> op==8
        &&& (info as u64) as int==op as int + sym as int*4294967296
    }
{
    let key=info as u64;
    let op=(key%4294967296u64) as u32;
    let sym=(key/4294967296u64) as usize;
    if (op!=1 && op!=6 && op!=7 && op!=8) ||
       (op==8)!=(sym==0) || (op==7)!=plt || (prefix && op!=8) {
        return None;
    }
    Some((op,sym))
}

pub open spec fn modular(base:usize,offset:usize,r:usize)->bool {
    let sum=base as int+offset;
    if sum<=usize::MAX {r as int==sum} else {r as int+usize::MAX as int+1==sum}
}

#[inline(always)]
fn add(base:usize,amount:usize)->(r:usize)
    ensures modular(base,amount,r)
{base.wrapping_add(amount)}

// The VM and C memory contract are outside the arithmetic proof. During
// initial loading only this thread accesses the private writable segment.
#[verifier::external_body]
unsafe fn write(_m:Image,at:usize,val:usize)
    requires slot_owned(_m,at)
{unsafe {core::ptr::with_exposed_provenance_mut::<usize>(at).write_unaligned(val)}}

#[allow(clippy::question_mark)]
#[allow(clippy::too_many_arguments)]
unsafe fn value(app:&Module,provider:&Module,root:Option<&Module>,deps:&[Module],r:&Rela,plt:bool,prefix:bool,startup:bool,filter:Option<&StartupFilter>)->(v:Option<usize>)
    requires app.tables_valid(),provider.tables_valid(),root.is_some() ==> root.unwrap().tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            filter.is_some() ==> filter.unwrap().valid()
    ensures
        v.is_some() ==> kind_ok(r.info,plt,prefix),
        v.is_some() && (r.info as u64) as int%4294967296==8 ==>
            modular(app.image.base,r.addend,v.unwrap())
{
    let Some((op,id))=kind(r.info,plt,prefix) else {return None;};
    if op==8 {return Some(add(app.image.base,r.addend));}
    let sym=if let Some(first)=root {
        if startup {unsafe {super::binding::bind_startup_component(app,first,provider,deps,id,filter)}}
        else{unsafe {super::binding::component_value(app,first,provider,deps,id)}}
    } else if !deps.is_empty() {unsafe {super::binding::bind_startup(app,provider,deps,id,filter)}}
      else {unsafe {bind(app,provider,id)}};
    let Some(s)=sym else {return None;};
    if op==1 {Some(add(s,r.addend))}
    else if r.addend==0 {Some(s)}
    else {None}
}

pub open spec fn kind_ok(info:usize,plt:bool,prefix:bool)->bool {
    let op=(info as u64) as int%4294967296;
    (op==1 || op==6 || op==7 || op==8) && (op==7)==plt && (prefix ==> op==8)
}


// General/local-dynamic per-DSO TLS only. Reject provider imports,
// initial-exec offsets and TLSDESC until their distinct lifetimes are modeled.
#[allow(clippy::question_mark)]
unsafe fn tls_value(m:&Module,module:usize,r:&Rela)->(v:Option<usize>)
    requires m.tables_valid()
    ensures v.is_some() ==> {
        let op=(r.info as u64) as int%4294967296;
        &&& 0<module<=33 && m.image.tls.memory>0
        &&& op==16 || op==17
        &&& op==16 ==> v.unwrap()==module && r.addend==0
        &&& op==17 ==> (v.unwrap() as int)<m.image.tls.memory && (r.info as u64)>=4294967296u64
    }
{
    let op=(r.info as u64)%4294967296u64;
    let id=((r.info as u64)/4294967296u64) as usize;
    if module==0 || module>33 || m.image.tls.memory==0 || (op!=16 && op!=17) ||
        (op==16 && r.addend!=0) {return None;}
    if id==0 {return if op==16 {Some(module)} else {None};}
    let Some(s)=(unsafe {super::binding::fetch(m,id)}) else {return None;};
    if !super::binding::tls_definition(&s,m.image.tls.memory) {return None;}
    if op==16 {return Some(module);}
    let value=add(s.value,r.addend);
    if value>=m.image.tls.memory {None} else {Some(value)}
}

fn startup_gd_value(op:u64,addend:usize,id:usize,value:usize,size:usize)->(r:Option<usize>)
    ensures r.is_some() ==> 0<id<=33 && value<size &&
        (op==16 && addend==0 && r.unwrap()==id
         || op==17 && r.unwrap()<size && r.unwrap() as int==value as int+
             (if addend<=isize::MAX as usize {addend as int}
              else {addend as int-usize::MAX as int-1}))
{
    if id==0 || id>33 || value>=size {return None;}
    if op==16 && addend==0 {Some(id)}
    else if op==17 {main_tls_offset(value,addend,size)}
    else {None}
}

// Connect the relocation word returned by the startup path to a named
// strong/default TLS definition in its actual supplying dependency.
pub open spec fn gd_from_row(m:Module,request:super::layout::Sym,
    dep:Module,name:super::binding::Name,offset:usize,id:usize,r:Rela,out:usize)->bool {
    let op=(r.info as u64) as int%4294967296;
    &&& name.valid(m.names)
    &&& name.text.lo as int==m.names.lo as int+request.name
    &&& super::binding::startup_tls_supply(dep,name.text,offset)
    &&& 0<id<=33 && offset<dep.image.tls.memory
    &&& (op==16 && r.addend==0 && out==id)
        || (op==17 && out<dep.image.tls.memory && out as int==offset as int+
            (if r.addend<=isize::MAX as usize {r.addend as int}
             else {r.addend as int-usize::MAX as int-1}))
}

#[allow(clippy::question_mark,clippy::too_many_arguments)]
unsafe fn startup_tls_value(m:&Module,root:&Module,lib:&Module,deps:&[Module],
     ids:&[usize;8],module:usize,r:&Rela)->(result:Option<usize>)
    requires m.tables_valid(),root.tables_valid(),lib.tables_valid(),
        forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid()
    ensures result.is_some() ==> {
        let slot=(r.info as u64) as int/4294967296;
        let row=super::layout::elf_symbol((m.symbols.lo as int+24*slot) as usize);
        &&& slot!=0 ==> 0<slot<m.count
        &&& slot!=0 && row.info==22 && row.other==0 ==> exists|j:int,q:super::binding::Name,off:usize|
            0<=j<deps.len() && j<8 && #[trigger] gd_from_row(*m,row,deps[j],q,off,ids[j],*r,result.unwrap())
    }
{
    let op=(r.info as u64)%4294967296u64;
    let index=((r.info as u64)/4294967296u64) as usize;
    if index==0 {return unsafe {tls_value(m,module,r)};}
    let Some(s)=(unsafe {super::binding::fetch(m,index)}) else {return None;};
    if s.info==22 && s.other==0 {
        let Some((id,value,size))=(unsafe {super::binding::startup_tls_find(m,&s,root,lib,deps,ids)})
            else {return None;};
        let out=startup_gd_value(op,r.addend,id,value,size);
        proof {
            if out.is_some() {
                let (j,q)=choose|j:int,q:super::binding::Name| 0<=j<deps.len() && j<8 && #[trigger] ids[j]==id
                    && deps[j].image.tls.memory==size && #[trigger] q.valid(m.names)
                    && q.text.lo as int==m.names.lo as int+s.name
                    && super::binding::startup_tls_supply(deps[j],q.text,value);
                assert(gd_from_row(*m,s,deps[j],q,value,ids[j],*r,out.unwrap()));
            }
        }
        out
    }else{unsafe {tls_value(m,module,r)}}
}

fn main_ie_route(kind:u64,plt:bool,relative_prefix:bool,plugin:bool)->(r:bool)
    ensures r==(kind==18 && !plt && !relative_prefix && !plugin)
{kind==18 && !plt && !relative_prefix && !plugin}

// Native x86-64 TLS variant II: the main module lies immediately below
// the thread pointer, with the SAME offset padding as runtime init_tls.
// Bounded and separately routed: never used for dlopen/DSO/provider IE.
#[cfg(target_arch = "x86_64")]
fn main_tls_distance(t:super::layout::Template)->(r:usize)
    requires 0<t.align<=2097152,0<t.memory<=536870912
    ensures t.memory<=r<t.memory as int+t.align,
      r as int==t.memory as int+
        (if (t.start as int+t.memory as int)%t.align as int==0 {0int}
         else {t.align as int-(t.start as int+t.memory as int)%t.align as int})
{
    if t.align==0 {return t.memory;} // Explicit guard removes the freestanding divide-panic dependency.
    let residue=((t.start%t.align)+(t.memory%t.align))%t.align;
    proof {vstd::arithmetic::div_mod::lemma_add_mod_noop(t.start as int,t.memory as int,t.align as int);}
    let pad=if residue==0 {0}else{t.align-residue};
    t.memory+pad
}
/// TLS variant I places the image above the thread pointer, at the least
/// offset of at least 16 that is congruent to its address. It is the same
/// value as the runtime's image_offset for the main module.
#[cfg(target_arch = "aarch64")]
fn main_tls_above(start:usize,align:usize)->(r:usize)
    requires 0<align<=2097152,
    ensures 16<=r<16+align,
        r as int==16+(start as int-16)%(align as int),
{
    if align==0 {return 16;} // Explicit guard removes the divide-panic dependency.
    let residue=start%align;
    let gap=16%align;
    let pad=if residue>=gap {residue-gap} else {align-gap+residue};
    proof {
        let a=align as int;
        vstd::arithmetic::div_mod::lemma_sub_mod_noop(start as int,16int,a);
        if residue>=gap {
            vstd::arithmetic::div_mod::lemma_small_mod(pad as nat,align as nat);
        } else {
            vstd::arithmetic::div_mod::lemma_mod_add_multiples_vanish(residue as int-gap as int,a);
            vstd::arithmetic::div_mod::lemma_small_mod(pad as nat,align as nat);
        }
    }
    16+pad
}

#[allow(clippy::question_mark)]
fn main_tls_offset(value:usize,addend:usize,mem:usize)->(r:Option<usize>)
    ensures r.is_some() ==> r.unwrap()<mem &&
        r.unwrap() as int==value as int+(if addend<=isize::MAX as usize {addend as int}
          else {addend as int-usize::MAX as int-1})
{
    let at=if addend<=isize::MAX as usize {
        let Some(n)=value.checked_add(addend) else {return None;};
        n
    }else{
        let mag=usize::MAX-addend+1;
        if mag>value {return None;}
        value-mag
    };
    if at<mem {Some(at)}else{None}
}

#[cfg(target_arch = "x86_64")]
fn main_tpoff(offset:usize,distance:usize)->(r:usize)
    requires offset<distance
    ensures r as int+distance as int==offset as int+usize::MAX as int+1
{usize::MAX-(distance-offset)+1}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::question_mark)]
unsafe fn main_tls_value(app:&Module,r:&Rela)->(v:Option<usize>)
    requires app.tables_valid()
    ensures v.is_some() ==> {
        let t=app.image.tls;
        &&& (r.info as u64)%4294967296u64==18
        &&& t.admissible(app.image.locked)
        &&& v.unwrap()>=usize::MAX-539000000
    }
{
    let op=(r.info as u64)%4294967296u64;
    let id=((r.info as u64)/4294967296u64) as usize;
    let t=app.image.tls;
    if op!=18 || id==0 || !t.validate(app.image.locked) {return None;}
    let Some(s)=(unsafe {super::binding::fetch(app,id)}) else {return None;};
    if !super::binding::tls_definition(&s,t.memory) {return None;}
    let Some(offset)=main_tls_offset(s.value,r.addend,t.memory) else {return None;};
    let distance=main_tls_distance(t);
    Some(main_tpoff(offset,distance))
}
#[cfg(target_arch = "aarch64")]
#[allow(clippy::question_mark)]
unsafe fn main_tls_value(app:&Module,r:&Rela)->(v:Option<usize>)
    requires app.tables_valid()
    ensures v.is_some() ==> {
        let t=app.image.tls;
        &&& (r.info as u64)%4294967296u64==18
        &&& t.admissible(app.image.locked)
        &&& 16<=v.unwrap()<539000000
    }
{
    let op=(r.info as u64)%4294967296u64;
    let id=((r.info as u64)/4294967296u64) as usize;
    let t=app.image.tls;
    if op!=18 || id==0 || !t.validate(app.image.locked) {return None;}
    let Some(s)=(unsafe {super::binding::fetch(app,id)}) else {return None;};
    if !super::binding::tls_definition(&s,t.memory) {return None;}
    let Some(offset)=main_tls_offset(s.value,r.addend,t.memory) else {return None;};
    Some(main_tls_above(t.start,t.align)+offset)
}

#[allow(clippy::too_many_arguments)]
unsafe fn apply(app:&Module,provider:&Module,root:Option<&Module>,deps:&[Module],tab:Span,plt:bool,prefix:usize,module:usize,startup:bool,ids:Option<&[usize;8]>,filter:Option<&StartupFilter>)->bool
    requires
        app.tables_valid(),provider.tables_valid(),root.is_some() ==> root.unwrap().tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
        filter.is_some() ==> filter.unwrap().valid(),
        (tab.lo==0 && tab.hi==0) || app.image.ro.inside(tab),
        (tab.hi-tab.lo)%24==0, prefix as int*24<=tab.hi-tab.lo
{
    let mut at=tab.lo;
    let mut count=0usize;
    while at<tab.hi
        invariant
            app.tables_valid(),provider.tables_valid(),root.is_some() ==> root.unwrap().tables_valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),tab.lo<=at<=tab.hi,
            filter.is_some() ==> filter.unwrap().valid(),
            (tab.lo==0 && tab.hi==0) || app.image.ro.inside(tab),
            at as int==tab.lo as int+count as int*24
        decreases tab.hi-at
    {
        if tab.hi-at<24 {return false;}
        let r=unsafe {rela(tab,at)};
        if !plt && count>=prefix && (r.info as u64)%4294967296u64==5 {
            if root.is_some() {return false;}
            let Some(x)=(unsafe {copy_plan(app,provider,&r)}) else {return false;};
            unsafe {copy_data(app.image,provider.image,x)};
        } else {
            let Some(dst)=slot(app.image,r.offset) else {return false;};
            let kind=(r.info as u64)%4294967296u64;
            let result=if main_ie_route(kind,plt,count<prefix,root.is_some()) {
                unsafe {main_tls_value(app,&r)}
            } else if (kind==16 || kind==17) && !plt && count>=prefix && root.is_some() {
                if let (Some(root),Some(ids))=(root,ids) {
                    unsafe {startup_tls_value(app,root,provider,deps,ids,module,&r)}
                } else {unsafe {tls_value(app,module,&r)}}
            } else {unsafe {value(app,provider,root,deps,&r,plt,count<prefix,startup,filter)}};
            let Some(v)=result else {return false;};
            unsafe {write(app.image,dst,v)};
        }
        at+=24;
        count+=1;
    }
    true
}

#[verifier::external_body]
unsafe fn protect(_locked:Span,lo:usize,bytes:usize)->bool
    requires
        lo>0,lo%PAGE==0,bytes>0,bytes%PAGE==0,lo<=_locked.lo,
        (_locked.lo as int) < lo as int+PAGE,lo as int+bytes==_locked.hi
{
    let rc:isize;
    unsafe {#[cfg(target_arch = "x86_64")] core::arch::asm!("syscall",inlateout("rax") 10usize=>rc,
            in("rdi") lo,in("rsi") bytes,in("rdx") 1usize,
            lateout("rcx") _,lateout("r11") _,options(nostack)); #[cfg(target_arch = "aarch64")] { rc = crate::arch::syscall(crate::arch::Word::word(10usize), crate::arch::Word::word(lo), crate::arch::Word::word(bytes), crate::arch::Word::word(1usize), 0, 0, 0) as _; }}
    rc==0
}

unsafe fn callbacks(m:&Module,tab:Span)->bool
    requires (tab.lo==0 && tab.hi==0) || m.image.locked.inside(tab)
{
    let mut at=tab.lo;
    while at<tab.hi
        invariant (tab.lo==0 && tab.hi==0) || m.image.locked.inside(tab),
                  tab.lo<=at<=tab.hi
        decreases tab.hi-at
    {
        if tab.hi-at<8 {return false;}
        let target=unsafe {address(tab,at)};
        if !m.image.text.has(target,1) {return false;}
        at+=8;
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn relocate_plugin(component:&Module,root:&Module,provider:&Module,deps:&[Module],module:usize,startup:bool,ids:Option<&[usize;8]>,filter:Option<&StartupFilter>)->bool
    requires component.valid(),root.valid(),provider.valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            filter.is_some() ==> filter.unwrap().valid()
{
    if !unsafe {apply(component,provider,Some(root),deps,component.rela,false,component.relatives,module,startup,ids,filter)} {return false;}
    if !unsafe {apply(component,provider,Some(root),deps,component.plt,true,0,module,startup,ids,filter)} {return false;}
    if !unsafe {callbacks(component,component.initial)} {return false;}
    if !unsafe {callbacks(component,component.finalizers)} {return false;}
    let w=component.image.protection;
    let lo=w.lo-w.lo%PAGE;
    unsafe {protect(w,lo,w.hi-lo)}
}

pub unsafe fn relocate(app:&Module,provider:&Module,deps:&[Module],filter:Option<&StartupFilter>)->bool
    requires app.valid(),provider.valid(),forall|j:int|0<=j<deps.len() ==> #[trigger] deps[j].tables_valid(),
            filter.is_some() ==> filter.unwrap().valid()
{
    if !unsafe {apply(app,provider,None,deps,app.rela,false,app.relatives,0,false,None,filter)} {return false;}
    if !unsafe {apply(app,provider,None,deps,app.plt,true,0,0,false,None,filter)} {return false;}
    if !unsafe {callbacks(app,app.initial)} {return false;}
    if !unsafe {callbacks(app,app.finalizers)} {return false;}
    let w=app.image.protection;
    let lo=w.lo-w.lo%PAGE;
    unsafe {protect(w,lo,w.hi-lo)}
}
}

use super::binding::{object, related};
verus! {
#[derive(Copy,Clone)]
struct Transfer{dst:Span,src:Span}
impl Transfer {
    spec fn valid(self,d:Image,s:Image)->bool {
        &&& d.data.inside(self.dst)
        &&& s.data.inside(self.src)
        &&& self.dst.hi<=d.dynamic.lo || self.dst.lo>=d.dynamic.hi
        &&& self.src.hi<=s.dynamic.lo || self.src.lo>=s.dynamic.hi
        &&& self.dst.hi<=self.src.lo || self.src.hi<=self.dst.lo
        &&& self.dst.hi-self.dst.lo==self.src.hi-self.src.lo
        &&& self.dst.hi-self.dst.lo<=isize::MAX
    }
}
#[allow(clippy::question_mark)]
unsafe fn copy_plan(app:&Module,provider:&Module,r:&Rela)->(x:Option<Transfer>)
    requires app.tables_valid(), provider.tables_valid()
    ensures x.is_some() ==> x.unwrap().valid(app.image,provider.image) &&
            x.unwrap().dst.lo as int==app.image.base as int+r.offset &&
            (r.info as u64) as int%4294967296==5 && r.addend==0,
            x.is_some() ==> {
                let id=((r.info as u64) as int/4294967296) as usize;
                let t=x.unwrap();
                exists|source_slot:usize,d:super::binding::Object,s:super::binding::Object| {
                    &&& #[trigger] super::binding::object_slot(*app,id,d)
                    &&& #[trigger] super::binding::object_slot(*provider,source_slot,s)
                    &&& super::binding::same_bytes(d.name.text,s.name.text)
                    &&& t.dst==d.memory && t.src==s.memory
                }
            }
{
    if r.addend!=0 || (r.info as u64)%4294967296u64!=5 {return None;}
    let id=((r.info as u64)/4294967296u64) as usize;
    let Some(d)=(unsafe {object(app,id)}) else {return None;};
    let Some(Some(s))=(unsafe {related(provider,d.name)}) else {return None;};
    let a=d.memory;
    let b=s.memory;
    if a.lo<app.image.base || a.lo-app.image.base!=r.offset ||
       a.hi-a.lo!=b.hi-b.lo || a.hi-a.lo>isize::MAX as usize ||
       (a.hi>b.lo && b.hi>a.lo) {return None;}
    proof {
        let source_slot=choose|i:usize| #[trigger] super::binding::object_slot(*provider,i,s);
        assert(super::binding::object_slot(*app,id,d) && super::binding::object_slot(*provider,source_slot,s));
    }
    Some(Transfer{dst:a,src:b})
}

// The C object, source initialization mask and raw provenance are modeled
// only at the memory boundary; the accepted disjoint extents are checked.
#[verifier::external_body]
unsafe fn copy_data(_d:Image,_s:Image,x:Transfer)
    requires x.valid(_d,_s)
{
    unsafe {
        core::ptr::copy_nonoverlapping(
            core::ptr::with_exposed_provenance::<core::mem::MaybeUninit<u8>>(x.src.lo),
            core::ptr::with_exposed_provenance_mut(x.dst.lo),x.dst.hi-x.dst.lo);
    }
}

#[allow(clippy::question_mark)]
unsafe fn data_target(app:&Module,provider:&Module,r:&Rela)->(x:Option<usize>)
    requires app.tables_valid(), provider.tables_valid()
    ensures x.is_some() ==> {
        &&& (r.info as u64) as int%4294967296==6 && r.addend==0
        &&& app.image.data.permits(x.unwrap(),1) || provider.image.data.permits(x.unwrap(),1)
    }
{
    if r.addend!=0 || (r.info as u64)%4294967296u64!=6 {return None;}
    let id=((r.info as u64)/4294967296u64) as usize;
    let Some(d)=(unsafe {object(provider,id)}) else {return None;};
    let Some(override_obj)=(unsafe {related(app,d.name)}) else {return None;};
    let Some(s)=override_obj else {return Some(d.memory.lo);};
    let a=d.memory;
    let b=s.memory;
    if a.hi-a.lo!=b.hi-b.lo ||
        (a.lo>=provider.image.locked.hi && b.lo<app.image.locked.hi) {return None;}
    Some(b.lo)
}

// The interpreter's first stage applied only the local RELATIVE prefix.
// Remaining entries must be GLOB_DAT for actual storage in one of these
// two images. Complete that binding and seal the provider before application
// relocation. This preserves identity for mutable copy-relocated globals.
pub unsafe fn rebind(app:&Module,provider:&Module)->bool
    requires app.tables_valid(),provider.valid()
{
    let table=provider.rela;
    let mut at=table.lo+provider.relatives*24;
    while at<table.hi
        invariant app.tables_valid(),provider.valid(), table==provider.rela,
                  table.lo<=at<=table.hi
        decreases table.hi-at
    {
        if table.hi-at<24 {return false;}
        let r=unsafe {rela(table,at)};
        let Some(dst)=slot(provider.image,r.offset) else {return false;};
        if !provider.image.locked.has(dst,8) {return false;}
        let Some(target)=(unsafe {data_target(app,provider,&r)}) else {return false;};
        unsafe {write(provider.image,dst,target)};
        at+=24;
    }
    let w=provider.image.protection;
    let lo=w.lo-w.lo%PAGE;
    unsafe {protect(w,lo,w.hi-lo)}
}
}
