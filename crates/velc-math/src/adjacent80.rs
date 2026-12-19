//! Native binary80 lattice with pinned x86-64 musl boundary behavior.
use core::arch::global_asm;
use vstd::prelude::*;
global_asm!(include_str!("adjacent80.S"));

verus! {
const TOP: u64 = 0x8000000000000000;
#[inline(always)]
fn nan80(m: u64, se: u16) -> (r: bool)
    ensures r == if (se & 32767) == 32767 {m != 0x8000000000000000}
        else {se & 32767 != 0 && m < 0x8000000000000000}
{
    let e=se&32767;
    if e==32767 {m != TOP} else {e != 0 && m < TOP}
}


spec fn exp80(se:u16)->int {
    if se>=32768 {se as int-32768} else {se as int}
}
spec fn rank80(m:u64,se:u16)->int {
    exp80(se)*9223372036854775808 +
      if m>=0x8000000000000000 {m as int-9223372036854775808}else{m as int}
}
spec fn canonical80(m:u64,se:u16)->bool {
    (exp80(se)==0 <==> m < 0x8000000000000000) &&
      (exp80(se)==32767 ==> m==0x8000000000000000)
}
spec fn exact_domain(m:u64,se:u16,inc:bool)->bool {
    canonical80(m,se) &&
    (if inc {exp80(se)<32767} else {rank80(m,se)>0}) &&
    !(!inc && m==0x8000000000000000 && se==32769)
}

// A rank change by one is precisely the adjacent canonical magnitude even
// when the significand wraps at a subnormal/normal or normal/normal edge.
proof fn rank_after80(m:u64,se:u16,inc:bool,r:(u64,u16,bool))
    requires exact_domain(m,se,inc), r==step_spec(m,se,inc)
    ensures canonical80(r.0,r.1),
        (r.1>=32768)==(se>=32768),
        rank80(r.0,r.1)==rank80(m,se)+(if inc {1} else {-1})
{
    if inc {
        if m==0x7fffffffffffffff || m==u64::MAX {
            assert(0<=exp80(se)<32767);
            assert(se<65535);
            assert(r.1 as int==se as int+1);
            assert(exp80(r.1)==exp80(se)+1);
            assert(r.0==0x8000000000000000);
        } else {
            assert(m<u64::MAX);
            assert(r.0 as int==m as int+1);
            assert(r.1==se);
        }
    } else if m==0 || m==0x8000000000000000 {
        assert(m!=0);
        assert(exp80(se)>0);
        assert(se>0);
        assert(r.1 as int==se as int-1);
        assert(exp80(r.1)==exp80(se)-1);
        if exp80(se)==1 {
            assert(se==1);
            assert(r.0==0x7fffffffffffffff);
        } else {
            assert(r.0==u64::MAX);
        }
    } else {
        assert(m>0);
        assert(r.0 as int==m as int-1);
        assert(r.1==se);
    }
}
#[inline(always)]
fn step80(m:u64,se:u16,inc:bool) -> (r:(u64,u16,bool))
    ensures
        if inc {
            if m == 9223372036854775807 || m == u64::MAX {
                r.0 == 0x8000000000000000 && r.1 == se.wrapping_add(1) && r.2
            } else {r.0 == m.wrapping_add(1) && r.1 == se && !r.2}
        } else {
            if m == 0 || m == 0x8000000000000000 {
                r.1 == se.wrapping_sub(1) && r.2 &&
                r.0 == if se == 1 {m.wrapping_sub(1)} else {u64::MAX}
            } else {r.0 == m.wrapping_sub(1) && r.1 == se && !r.2}
        },
        // The pinned implementation tests signed exponent as a whole on
        // downward transition. Preserve, and make the sole canonical
        // negative normal-to-subnormal anomaly a distinct proof case.
        (!inc && m==0x8000000000000000 && se==0x8001) ==>
            r.0==u64::MAX && r.1==0x8000 && r.2,
        (!inc && m==0x8000000000000000 && se==1) ==>
            r.0==0x7fffffffffffffff && r.1==0 && r.2,
        (inc && m==0x7fffffffffffffff) ==>
            r.0==0x8000000000000000 && r.1==se.wrapping_add(1) && r.2,
        exact_domain(m,se,inc) ==> canonical80(r.0,r.1) &&
            (r.1>=32768)==(se>=32768) &&
            rank80(r.0,r.1)==rank80(m,se)+(if inc {1} else {-1}),
{
    let r = if inc {
        if m == 0x7fffffffffffffff || m == u64::MAX {
            (TOP,se.wrapping_add(1),true)
        } else {
            (m.wrapping_add(1),se,false)
        }
    } else if m == 0 || m == TOP {
        let e=se.wrapping_sub(1);
        (if e==0 {m.wrapping_sub(1)} else {u64::MAX},e,true)
    } else {
        (m.wrapping_sub(1),se,false)
    };
    proof { if exact_domain(m,se,inc) { rank_after80(m,se,inc,r); } }
    r
}

#[inline(always)]
fn plan80(m: u64, se: u16, y: u16, greater: bool, snapshot: u16)
    -> (r: (u64, u16, u32))
    ensures
        (m==0 && se & 32767==0) ==> r.0==1 && r.1==y & 32768 && r.2==1,
        (m!=0 || se & 32767!=0) ==> {
            let step=step_spec(m,se,greater != (se >=32768));
            r.0==step.0 && r.1==(if step.2 {step.1} else {snapshot}) &&
            r.2==if step.1 & 32767 == 32767 {2u32} else if step.1 & 32767==0 {1u32} else {0u32}
        }
{
    if m==0 && se & 32767==0 {return (1,y&32768,1);}
    let out=step80(m,se,greater!=(se >=32768));
    let e=out.1&32767;
    (out.0,if out.2 {out.1}else{snapshot},if e==32767 {2}else if e==0 {1}else{0})
}
spec fn step_spec(m:u64,se:u16,inc:bool)->(u64,u16,bool) {
    if inc {
        if m==0x7fffffffffffffff || m==u64::MAX {(0x8000000000000000,se.wrapping_add(1),true)}
        else {(m.wrapping_add(1),se,false)}
    } else if m==0 || m==0x8000000000000000 {
        (if se==1 {m.wrapping_sub(1)}else{u64::MAX},se.wrapping_sub(1),true)
    } else {(m.wrapping_sub(1),se,false)}
}
}

#[repr(C)]
pub(crate) struct Plan {
    m: u64,
    control: u64,
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn __velc_adjacent80_plan(
    m: u64,
    se: u16,
    y: u16,
    greater: u32,
    snapshot: u16,
) -> Plan {
    let (m, se, flags) = plan80(m, se, y, greater != 0, snapshot);
    Plan {
        m,
        control: (se as u64) | ((flags as u64) << 16),
    }
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn __velc_adjacent80_nan(xm: u64, xe: u16, ym: u64, ye: u16) -> u32 {
    (nan80(xm, xe) || nan80(ym, ye)) as u32
}
