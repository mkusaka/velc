//! Bounded walk of the Linux process stack. Kernel-provided terminators
//! and live mapping are assumed; offset arithmetic and policy are checked.
use super::layout::describe;
use super::layout::{Image, PAGE, Span, address, octet};

use super::tables::{Module, metadata};
use vstd::prelude::*;
verus! {

pub struct Startup { pub name:usize,pub vdso:usize, pub argc:usize,pub exec:usize,pub phdr:usize,pub count:usize,pub entry:usize }

const ENTRIES:usize=34;

fn accept(a:&[usize;34],seen:&[bool;34],interpreter:usize,argc:usize)->(r:Option<Startup>)
    ensures r.is_some() ==> {
        &&& a[7]==interpreter && a[4]==56 && a[23]==0
        &&& a[11]==a[12] && a[13]==a[14]
        &&& a[3]>=PAGE+64 && 0<a[5]<=65535 && a[9]!=0
        &&& r.unwrap().argc==argc && r.unwrap().exec as int+64==a[3]
        &&& r.unwrap().phdr==a[3] && r.unwrap().count==a[5] && r.unwrap().entry==a[9]
    }
{
    if !seen[11] || !seen[12] || !seen[13] || !seen[14] || !seen[23] ||
        a[11]!=a[12] || a[13]!=a[14] || a[23]!=0 ||
        a[7]!=interpreter || a[6]!=PAGE || a[4]!=56 || a[3]<PAGE+64 || a[5]==0 || a[5]>65535 ||
        a[9]==0 || a[25]==0 {return None;}
    Some(Startup{argc,name:a[31],vdso:a[33],exec:a[3]-64,phdr:a[3],count:a[5],entry:a[9]})
}

#[allow(clippy::manual_is_multiple_of)]
unsafe fn initial(stack:usize,interpreter:usize)->(r:Option<Startup>)
    ensures r.is_some() ==> r.unwrap().argc<=i32::MAX && r.unwrap().exec>=PAGE &&
        r.unwrap().exec as int+64==r.unwrap().phdr
{
    // Linux's maximum initial argv/env byte budget is below this profile
    // bound. It is not permission to dereference an arbitrary stack.
    let block=Span::at(stack,0,8*1024*1024);
    if !block.has(stack,8*1024*1024) || stack%8!=0 {return None;}
    let argc=unsafe {address(block,stack)};
    if argc>1048574 {return None;}
    let mut next=stack+8*(argc+1);
    if unsafe {address(block,next)}!=0 {return None;}
    next+=8;
    while next<block.hi
        invariant block.valid(),block.lo<=next<=block.hi, argc<=1048574
        decreases block.hi-next
    {
        if block.hi-next<8 {return None;}
        let entry=unsafe {address(block,next)};
        next+=8;
        if entry==0 {break;}
    }
    let mut a=[0usize;34];
    let mut seen=[false;34];
    while next<block.hi
        invariant block.valid(),block.lo<=next<=block.hi, argc<=1048574
        decreases block.hi-next
    {
        if block.hi-next<16 {return None;}
        let key=unsafe {address(block,next)};
        let value=unsafe {address(block,next+8)};
        if key==0 {return accept(&a,&seen,interpreter,argc);}
        // Unused entries have the key AT_IGNORE, any number of times.
        if key<ENTRIES && key!=1 {
            if seen[key] {return None;}
            seen[key]=true;
            a[key]=value;
        }
        next+=16;
    }
    None
}

#[derive(Copy,Clone)]
pub struct Plan {pub name:usize,pub vdso:usize,pub stack:usize,pub argc:usize,pub app:Module,pub library:Module}
impl Plan {
    pub open spec fn valid(self)->bool {
        &&& self.app.valid() && self.library.valid()
        &&& self.stack>0 && self.argc<=i32::MAX
        &&& self.app.image.data.hi<=self.library.image.ro.lo ||
            self.library.image.data.hi<=self.app.image.ro.lo
    }
}

fn matches_aux(info:&Startup,image:Image)->(r:bool)
    ensures r==(image.phdr.lo==info.phdr && image.count==info.count &&
                image.entry==info.entry)
{
    image.phdr.lo==info.phdr && image.count==info.count && image.entry==info.entry
}

#[allow(clippy::question_mark)]
pub unsafe fn prepare(stack:usize,base:usize)->(r:Option<Plan>)
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().stack==stack &&
                       r.unwrap().library.image.base==base
{
    if stack==0 || base==0 {return None;}
    let Some(info)=(unsafe {initial(stack,base)}) else {return None;};
    let Some(program)=(unsafe {describe(info.exec,true,false)}) else {return None;};
    if !matches_aux(&info,program) {return None;}
    let path=program.interp;
    if path.hi-path.lo<2 || unsafe {octet(path,path.hi-1)}!=0 || unsafe {octet(path,path.lo)}==0 {
        return None;
    }
    let Some(runtime)=(unsafe {describe(base,false,false)}) else {return None;};
    if program.data.hi>runtime.ro.lo && runtime.data.hi>program.ro.lo {return None;}
    let Some(app)=(unsafe {metadata(program,true,false)}) else {return None;};
    let Some(library)=(unsafe {metadata(runtime,false,false)}) else {return None;};

    Some(Plan{stack,argc:info.argc,name:info.name,vdso:info.vdso,app,library})
}
}

verus! {
pub fn entry(stack:usize,expected:usize,text:Span,main:usize,argc:i32,argv:usize)->(r:bool)
    ensures r <==> stack>0 && stack as int+8==argv && expected==argc as int && text.permits(main,1)
{
    stack>0 && stack<=usize::MAX-8 && stack+8==argv &&
        argc>=0 && expected==argc as usize && text.has(main,1)
}

#[verifier::external_body]
unsafe fn invoke(_text:Span,p:usize)
    requires _text.permits(p,1)
{
    let callback: unsafe extern "C" fn() = unsafe {core::mem::transmute(p)};
    unsafe { callback() };
}

// Dispatch only inside application text, checking position again even
// though the callback array was validated before RELRO was applied.
pub unsafe fn hooks(text:Span,v:Span,special:usize,reverse:bool)->bool
{
    if special!=0 && !text.has(special,1) {return false;}
    if v.hi<v.lo || (v.hi>v.lo && v.lo==0) {return false;}
    if !reverse && special!=0 {unsafe {invoke(text,special)};}
    let mut lo=v.lo;
    let mut hi=v.hi;
    while lo<hi
        invariant v.lo<=lo<=hi<=v.hi,
                  v.lo==0 ==> v.hi==0,
                  special==0 || text.permits(special,1)
        decreases hi-lo
    {
        if hi-lo<8 {return false;}
        let at=if reverse {hi-8} else {lo};
        let f=unsafe {address(v,at)};
        if !text.has(f,1) {return false;}
        unsafe {invoke(text,f)};
        if reverse {hi-=8;} else {lo+=8;}
    }
    if reverse && special!=0 {unsafe {invoke(text,special)};}
    true
}
}
