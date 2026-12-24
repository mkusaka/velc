//! Two-pass allocated formatting. We validate the real allocation length,
//! which pointer is transferred to the caller, and the release decision on
//! a changed second pass. Physical allocation and both render passes remain
//! explicit interfaces; their byte effects are not postulated as verified.
use vstd::prelude::*;

verus! {

pub(super) struct Publication {
    pub(super) status:i32,
    pub(super) slot:*mut u8,
    pub(super) discard:*mut u8,
    pub(super) overflow:bool,
}

#[inline(always)]
pub(super) fn reserve_count(first:i32)->(cap:Option<usize>)
    ensures cap.is_none() <==> first<0,
        cap.is_some() ==> 0<cap.unwrap()<=2147483648 &&
            cap.unwrap() as int == first as int + 1
{
    if first<0 {None} else {Some((first as usize)+1)}
}

/// An unsuccessful allocation stores NULL; unsuccessful second passes
/// cannot publish the temporary or leak ownership through the result.
#[inline(always)]
pub(super) fn finish(asked:usize,buf:*mut u8,second:i32)->(o:Publication)
    requires 0<asked<=2147483648
    ensures
        o.status>=0 <==> buf as usize!=0 && second>=0 && (second as int)+1==asked,
        o.status>=0 ==> o.status==second && o.slot==buf && o.discard as usize==0,
        o.status<0 ==> o.status == -1 && o.slot as usize==0,
        o.status<0 && buf as usize!=0 ==> o.discard==buf,
        buf as usize==0 ==> o.discard as usize==0 && !o.overflow,
        o.overflow == (buf as usize!=0 && second>=0 && second as int+1!=asked),
{
    let fits=second>=0 && (second as usize)+1==asked;
    let ok=buf as usize!=0 && fits;
    Publication {
        status:if ok{second}else{-1},
        slot:if ok{buf}else{core::ptr::null_mut()},
        discard:if ok{core::ptr::null_mut()}else{buf},
        overflow:buf as usize!=0 && second>=0 && !fits,
    }
}
}
