//! The services database reader shared by every service lookup.
use super::caller::{at, at_mut};
use core::ffi::{CStr, c_char, c_void};
use vstd::prelude::*;

const SERVICES: &CStr = c"/etc/services";
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn __errno_location() -> *mut i32;
}

verus! {
/// Opens the file. The error is an errno.
#[verifier::external_body]
#[inline(always)]
fn open_services()->Result<i32,i32> {
    // SAFETY: a constant path; the runtime owns an errno slot for every thread.
    unsafe {
        let fd=open(SERVICES.as_ptr(),0o2000000);
        if fd<0 {Err(__errno_location().read())} else {Ok(fd)}
    }
}

/// Reads the next bytes of the file. The result is zero at its end and negative
/// for an error.
#[verifier::external_body]
#[inline(always)]
fn fill(fd:i32,block:&mut [u8;1024])->(r:isize)
    ensures r<=1024,
{
    // SAFETY: the block is live for its whole length.
    unsafe {read(fd,block.as_mut_ptr().cast(),block.len())}
}

/// Closes the descriptor and keeps errno.
#[verifier::external_body]
#[inline(always)]
fn close_services(fd:i32) {
    // SAFETY: the descriptor came from `open_services`; the runtime owns errno.
    unsafe {
        let errno=__errno_location();
        let saved=errno.read();
        close(fd);
        errno.write(saved);
    }
}

/// There is a zero in the line.
pub(super) open spec fn ended(line:Seq<u8>)->bool {
    exists|k:int|0<=k<line.len() && #[trigger] line[k]==0
}

/// The records of the file. They are the fragments that musl's fgets(128) yields,
/// so an overlong line is several records.
pub(super) struct Table {fd:i32,block:[u8;1024],at:usize,end:usize}

pub(super) closed spec fn sound(t:Table)->bool {t.at<=t.end<=1024}

pub(super) fn services()->(r:Result<Table,i32>)
    ensures r.is_ok() ==> sound(r.unwrap()),
{
    match open_services() {
        Ok(fd)=>Ok(Table{fd,block:[0;1024],at:0,end:0}),
        Err(e)=>Err(e),
    }
}

impl Table {
    /// The next record, with a zero at its end. False at the end of the file.
    #[verifier::exec_allows_no_decreases_clause]
    pub(super) fn next(&mut self,line:&mut [u8;128])->(r:bool)
        requires sound(*old(self)),
        ensures sound(*final(self)),r ==> ended(final(line)@),
    {
        let mut used=0usize;
        loop
            invariant sound(*self),used<127,
        {
            if self.at==self.end {
                let r=fill(self.fd,&mut self.block);
                if r<=0 {
                    if r!=0 || used==0 {return false;}
                    *at_mut(line,used)=0;
                    assert(line@[used as int]==0);
                    return true;
                }
                self.at=0;
                self.end=r as usize;
            }
            let byte=*at(&self.block,self.at);
            self.at+=1;
            *at_mut(line,used)=byte;
            used+=1;
            if used==127 || byte==b'\n' {
                *at_mut(line,used)=0;
                assert(line@[used as int]==0);
                return true;
            }
        }
    }

    pub(super) fn close(self) {close_services(self.fd)}
}
}
