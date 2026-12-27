//! Monetary layout for the built-in locales (no currency symbol or grouping).
#![allow(clippy::implicit_saturating_sub, clippy::manual_range_contains)] // as the verifier reads them
use super::{Args, Array, EINVAL, EOVERFLOW, Input, Out, Spec, Target, VaList, double};
use core::ffi::{c_char, c_void};
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
const E2BIG:i32=7;
fn mon_width(lp:usize,rp:usize,fw:usize,left:bool)->(r:Option<(i32,i32)>)
 ensures match r {
   Some((w,p))=>p as int==rp && w as int==if !left&&fw>lp+1+rp {fw as int}else{lp+1+rp},
   None=>lp+1+rp>i32::MAX as int || (!left&&fw>i32::MAX as int),
 },
{
    if lp>i32::MAX as usize||rp>i32::MAX as usize{return None;}
    let total=lp+1+rp;
    let w=if !left&&fw>total {fw}else{total};
    if w>i32::MAX as usize{return None;}
    Some((w as i32,rp as i32))
}
/// The number here, or zero.
fn dim(f:&mut Input<'_>)->(r:Result<usize,i32>)
    ensures final(f).rest().len()<=old(f).rest().len(),
{
    let b=f.peek();
    if b<b'0' || b>b'9' {return Ok(0);}
    match f.number() {Some(n)=>Ok(n),None=>Err(EOVERFLOW)}
}
/// Goes past the flags. Tells whether one of them asks for the left side.
fn flags(f:&mut Input<'_>)->(r:Result<bool,i32>)
    ensures final(f).rest().len()<=old(f).rest().len(),
{
    let mut left=false;
    loop
        invariant f.rest().len()<=old(f).rest().len(),
        decreases f.rest().len(),
    {
        match f.peek() {
            b'='=>{
                f.pop();
                if f.pop()==0 {return Err(EINVAL);}
            }
            b'-'=>{
                f.pop();
                left=true;
            }
            b'^'|b'('|b'+'|b'!'=>{f.pop();}
            _=>return Ok(left),
        }
    }
}
/// Width and precision of the conversion here.
fn directive(f:&mut Input<'_>)->(r:Result<(i32,i32),i32>)
    ensures final(f).rest().len()<=old(f).rest().len(),r matches Ok(x) ==> 0<=x.0 && 0<=x.1,
{
    let left=flags(f)?;
    let fw=dim(f)?;
    let mut lp=0;
    if f.peek()==b'#' {
        f.pop();
        lp=dim(f)?;
    }
    let mut rp=2;
    if f.peek()==b'.' {
        f.pop();
        rp=dim(f)?;
    }
    let code=f.pop();
    if code!=b'i' && code!=b'n' {return Err(EINVAL);}
    match mon_width(lp,rp,fw,left) {Some(x)=>Ok(x),None=>Err(EOVERFLOW)}
}
/// Fills the array. The zero behind the last number is there, unless there is no
/// place for it, or a character took it.
///
/// # Safety
/// The arguments are of the kinds that the format names.
unsafe fn fill(array:Array<'_,u8>,mut f:Input<'_>,args:&mut Args)->Result<usize,i32>
    requires array.all().len()==0,
{
    let n=array.cap();
    let mut array=array;
    let mut open=false;
    let mut result=Ok(());
    loop
        invariant array.all().len()==0,open ==> array.most()>0,
        decreases f.rest().len(),
    {
        if array.cap()==0 {break;}
        let byte=f.pop();
        if byte==0 {break;}
        let pair=f.peek()==b'%';
        if byte!=b'%' || pair {
            if byte==b'%' {f.pop();}
            array.push(0,byte);
            array=array.rest(1);
            open=false;
            continue;
        }
        let (width,precision)=match directive(&mut f) {
            Ok(x)=>x,
            Err(e)=>{result=Err(e);break;}
        };
        let bits=match unsafe{args.double_bits()} {
            Ok(bits)=>bits,
            Err(e)=>{result=Err(e);break;}
        };
        let sp=Spec{flags:0,width:width as usize,prec:Some(precision as usize),len:0,conv:b'f'};
        let mut out=Out::new(Target::Buffer(array));
        let printed=double(&sp,&mut out,bits);
        let Some((mut all,len))=out.release() else {return Err(EINVAL);};
        let cap=all.cap();
        if printed.is_err() || len>=cap {
            if cap!=0 {all.push(if len<cap {len} else {cap-1},0);}
            return Err(E2BIG);
        }
        array=all.rest(len);
        open=true;
    }
    if open {array.push(0,0);}
    match result {
        Ok(_)=>{
            let left=array.cap();
            Ok(if left<=n {n-left} else {0})
        }
        Err(e)=>Err(e),
    }
}
}
fn dispatch(p: *mut c_char, n: usize, f: *const c_char, ap: *const VaList) -> isize {
    // Callers may pass a size that no object has.
    let n = n.min(isize::MAX as usize);
    // SAFETY: the C caller gives an array, a format that ends and stays during the
    // call, and the arguments that it names.
    match unsafe {
        fill(
            Array::new(p.cast(), n),
            Input::new(f.cast()),
            &mut Args::new(ap),
        )
    } {
        Ok(k) => k as isize,
        Err(e) => {
            unsafe {
                __errno_location().write(e);
            }
            -1
        }
    }
}
#[unsafe(no_mangle)]
extern "C" fn __velc_vmon(p: *mut c_char, n: usize, f: *const c_char, ap: *const VaList) -> isize {
    dispatch(p, n, f, ap)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_vmon_l(
    p: *mut c_char,
    n: usize,
    _l: *mut c_void,
    f: *const c_char,
    ap: *const VaList,
) -> isize {
    dispatch(p, n, f, ap)
}
