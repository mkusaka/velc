//! Start of the process. The kernel's stack and the two images that it mapped
//! are taken as it made them; what their numbers say is checked.
use super::layout::{Image, PAGE, Span, address, describe, octet};
use super::records::{Pairs, Words, auxiliary};
use super::space::kernel_image;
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

/// # Safety
/// `stack` is the stack as the kernel made it for this process.
#[allow(clippy::manual_is_multiple_of)]
unsafe fn initial(stack:*const usize,interpreter:usize)->(r:Option<Startup>)
    ensures r.is_some() ==> r.unwrap().argc<=i32::MAX && r.unwrap().exec>=PAGE &&
        r.unwrap().exec as int+64==r.unwrap().phdr
{
    if stack.addr()%8!=0 {return None;}
    // SAFETY: the count of the arguments is there, and by the condition above.
    let argc=unsafe {Words::new(stack,8)}.next()?;
    if argc>1048574 {return None;}
    let mut pairs=unsafe {Pairs::new(auxiliary(stack))};
    let mut a=[0usize;34];
    let mut seen=[false;34];
    while let Some((key,value))=pairs.next()
        decreases pairs.left()
    {
        // Unused entries have the key AT_IGNORE, any number of times.
        if key<ENTRIES && key!=1 {
            if seen[key] {return None;}
            seen[key]=true;
            a[key]=value;
        }
    }
    accept(&a,&seen,interpreter,argc)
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

/// # Safety
/// The kernel started this process with `stack`, and mapped the interpreter at
/// `base` and the program where the auxiliary vector says.
#[allow(clippy::question_mark)]
pub unsafe fn prepare(stack:*const usize,base:usize)->(r:Option<Plan>)
    ensures r.is_some() ==> r.unwrap().valid() && r.unwrap().stack==stack@.addr &&
                       r.unwrap().library.image.base==base
{
    if stack.addr()==0 || base==0 {return None;}
    let Some(info)=(unsafe {initial(stack,base)}) else {return None;};
    let Some(program)=describe(info.exec,true,false,unsafe {kernel_image(info.exec)}) else {return None;};
    if !matches_aux(&info,program) {return None;}
    let path=program.interp;
    if path.hi-path.lo<2 || unsafe {octet(path,path.hi-1)}!=0 || unsafe {octet(path,path.lo)}==0 {
        return None;
    }
    let Some(runtime)=describe(base,false,false,unsafe {kernel_image(base)}) else {return None;};
    if program.data.hi>runtime.ro.lo && runtime.data.hi>program.ro.lo {return None;}
    let Some(app)=metadata(program,true,false) else {return None;};
    let Some(library)=metadata(runtime,false,false) else {return None;};

    Some(Plan{stack:stack.addr(),argc:info.argc,name:info.name,vdso:info.vdso,app,library})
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
pub fn hooks(text:Span,v:Span,special:usize,reverse:bool)->bool
    requires v.cells()
{
    if special!=0 && !text.has(special,1) {return false;}
    if v.hi<v.lo || (v.hi>v.lo && v.lo==0) {return false;}
    if !reverse && special!=0 {unsafe {invoke(text,special)};}
    let mut lo=v.lo;
    let mut hi=v.hi;
    while lo<hi
        invariant v.cells(),v.lo<=lo<=hi<=v.hi,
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
