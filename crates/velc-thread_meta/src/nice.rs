//! Linux self-only exported nice(3), pinned musl 1.2.6 clamp and errno.
use vstd::prelude::*;

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn getpriority(which: i32, who: u32) -> i32;
    fn setpriority(which: i32, who: u32, prio: i32) -> i32;
}

const PRIO_PROCESS: i32 = 0;

verus! {
#[inline(always)]
fn need_base(inc:i32)->(r:bool)
    ensures r==(-40<inc<40)
{(-39..=39).contains(&inc)}

#[inline(always)]
fn plan_priority(inc:i32,base:i32)->(r:i32)
    ensures -20<=r<=19,
        ((-40<inc<40) ==> r as int==clip(inc as int+base as int)),
        ((inc<=-40 || 40<=inc) ==> r as int==clip(inc as int)),
        (-20<=base<=19 ==> r as int==clip(inc as int+base as int))
{
    // Exact across normal kernel results and the getpriority sentinel;
    // widening also keeps the arithmetic defined for any i32 observation.
    let n=if need_base(inc) {inc as i64+base as i64}else{inc as i64};
    if n< -20 {-20} else if n>19 {19} else {n as i32}
}

spec fn clip(n:int)->int { if n< -20 {-20} else if n>19 {19} else {n} }

#[inline(always)]
fn denied(e:i32)->(r:i32)
    ensures r==if e==13 {1i32}else{e}
{if e==13 {1}else{e}}
}

#[unsafe(no_mangle)]
pub extern "C" fn nice(inc: i32) -> i32 {
    let base = if need_base(inc) {
        unsafe { getpriority(PRIO_PROCESS, 0) }
    } else {
        0
    };
    let requested = plan_priority(inc, base);
    if unsafe { setpriority(PRIO_PROCESS, 0, requested) } == 0 {
        requested
    } else {
        let errno = unsafe { __errno_location() };
        unsafe { errno.write(denied(errno.read())) };
        -1
    }
}
