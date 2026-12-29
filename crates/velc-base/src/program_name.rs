//! Kernel initial argv/AT_EXECFN projection. The exported globals intentionally
//! remain writable and may be reassigned by a native C application.
use crate::auxv as initial;
use core::{
    ffi::{CStr, c_char},
    ptr,
};
use vstd::prelude::*;

#[cfg_attr(not(test), unsafe(no_mangle))]
static mut __progname: *mut c_char = ptr::null_mut();
#[cfg_attr(not(test), unsafe(no_mangle))]
static mut __progname_full: *mut c_char = ptr::null_mut();

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak program_invocation_short_name, program_invocation_name",
    ".set program_invocation_short_name, __progname",
    ".set program_invocation_name, __progname_full"
);

verus! {
fn basename(bytes:&[u8])->(r:usize)
 ensures r<=bytes.len(),
    r>0 ==> bytes[r-1]==b'/',
    forall |i:int| r<=i<bytes.len() ==> bytes[i]!=b'/'
{
    let mut i=bytes.len();
    while i>0
      invariant i<=bytes.len(),
        forall |j:int| i<=j<bytes.len() ==> bytes[j]!=b'/'
      decreases i
    {
        if bytes[i-1]==b'/' {return i;}
        i-=1;
    }
    0
}
}

/// # Safety
/// The initial argument and auxiliary vector must have their kernel layout and lifetime.
#[inline]
pub unsafe fn initialize(argv0: *mut c_char, auxv: *const usize) {
    let mut name = argv0;
    if name.is_null() {
        // AT_EXECFN is an optional terminated kernel string; do not make
        // a missing optional tag set errno before startup callbacks.
        let (execfn, _) = unsafe { initial::lookup(auxv, 31, initial::pairs(auxv)) };
        name = ptr::with_exposed_provenance_mut(execfn);
        if name.is_null() {
            name = c"".as_ptr().cast_mut();
        }
    }
    let bytes = unsafe { CStr::from_ptr(name).to_bytes() };
    unsafe {
        __progname_full = name;
        __progname = name.add(basename(bytes));
    }
}
