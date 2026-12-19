#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char},
    ptr, slice,
};
use vstd::prelude::*;
verus! {
fn first(b:&[u8])->(p:usize)
 ensures p<=b.len(),p<b.len() ==> b[p as int]==44,
 forall|i:int| 0<=i<p ==> #[trigger] b[i]!=44
{
 let mut i=0usize;
 while i<b.len()
 invariant i<=b.len(),forall|j:int| 0<=j<i ==> #[trigger] b[j]!=44
 decreases b.len()-i
 {if b.get(i).copied()==Some(44){return i;}i+=1;}
 i
}
fn cursor(p:usize,n:usize)->(r:(usize,bool))
 requires p<=n
 ensures r.0<=n,r.1==(p<n),
 r.0 as int==if p<n{p as int+1}else{n as int}
{if p<n{(p+1,true)}else{(p,false)}}
fn prefix(b:&[u8],k:&[u8])->(r:bool)
 ensures r == (k.len()<=b.len() && forall|i:int| 0<=i<k.len() ==> #[trigger] k[i]==b[i])
{
 if k.len()>b.len(){return false;}
 let mut i=0usize;
 while i<k.len()
 invariant i<=k.len(),k.len()<=b.len(),forall|j:int| 0<=j<i ==> #[trigger] k[j]==b[j]
 decreases k.len()-i
 {
  if k.get(i)!=b.get(i){
   assert(k[i as int]!=b[i as int]);
   return false;
  }
  i+=1;
 }
 true
}
fn match_key(b:&[u8],k:&[u8])->(r:(bool,Option<usize>))
 ensures r.0==(k.len()<=b.len() && (forall|i:int| 0<=i<k.len() ==> #[trigger] k[i]==b[i]) &&
                  (k.len()==b.len() || b[k.len() as int]==61)),
         r.1.is_some() ==> r.0 && r.1.unwrap() as int==k.len() as int+1 && r.1.unwrap()<=b.len(),
         r.0 && k.len()<b.len() ==> r.1.is_some()
{
 if !prefix(b,k){return(false,None);}
 if k.len()==b.len(){return(true,None);}
 if b.get(k.len()).copied()==Some(61){(true,Some(k.len()+1))}else{(false,None)}
}
}
/// # Safety
/// Input is a writable C string, keys a readable NULL-terminated pointer
/// array of readable C strings, and opt/value writable pointer slots.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getsubopt(
    opt: *mut *mut c_char,
    keys: *const *mut c_char,
    value: *mut *mut c_char,
) -> i32 {
    let p = unsafe { opt.read() };
    unsafe {
        value.write(ptr::null_mut());
    }
    let (n, at) = {
        let b = unsafe { CStr::from_ptr(p) }.to_bytes();
        (b.len(), first(b))
    };
    let (next, split) = cursor(at, n);
    unsafe {
        if split {
            p.add(at).write(0);
        }
        opt.write(p.add(next));
    }
    let b = unsafe { slice::from_raw_parts(p.cast::<u8>(), at) };
    for i in 0..=i32::MAX as usize {
        let k = unsafe { keys.add(i).read() };
        if k.is_null() {
            break;
        }
        let k = unsafe { CStr::from_ptr(k) }.to_bytes();
        let (found, v) = match_key(b, k);
        if found {
            if let Some(v) = v {
                unsafe {
                    value.write(p.add(v));
                }
            }
            return i as i32;
        }
    }
    -1
}
