#![no_std]
use vstd::prelude::*;

verus! {
extern "C" fn gamma80_degree(table: u32) -> (degree: u32)
    ensures
        degree as int == if table == 0 { 7int } else { 8int },
        degree as int + 1 == if table == 0 { 8int } else { 9int },
{
    if table == 0 { 7 } else { 8 }
}
}

core::arch::global_asm!(include_str!("gamma80.S"), degree = sym gamma80_degree);
