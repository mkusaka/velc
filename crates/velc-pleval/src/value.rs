//! Scoped value operations for the pinned musl plural-expression dialect.
//! No public entry point, parser, catalog lookup, or errno access.
use vstd::prelude::*;

verus! {
#[derive(Clone, Copy)]
pub enum BinOp {
    Or,
    And,
    Equal,
    NotEqual,
    GreaterEqual,
    LessEqual,
    Greater,
    Less,
    Add,
    Subtract,
    Multiply,
    Remainder,
    Divide,
}

pub enum Literal {
    Value(u64),
    ReservedMax,
    Overflow,
}

pub open spec fn bin_value(op: BinOp, a: u64, b: u64) -> Option<u64> {
    match op {
        BinOp::Or => Some((a != 0 || b != 0) as u64),
        BinOp::And => Some((a != 0 && b != 0) as u64),
        BinOp::Equal => Some((a == b) as u64),
        BinOp::NotEqual => Some((a != b) as u64),
        BinOp::GreaterEqual => Some((a >= b) as u64),
        BinOp::LessEqual => Some((a <= b) as u64),
        BinOp::Greater => Some((a > b) as u64),
        BinOp::Less => Some((a < b) as u64),
        BinOp::Add => Some(((a as int + b as int) % 18446744073709551616int) as u64),
        BinOp::Subtract => Some(((a as int - b as int) % 18446744073709551616int) as u64),
        BinOp::Multiply => Some(((a as int * b as int) % 18446744073709551616int) as u64),
        BinOp::Remainder => if b == 0 { None } else { Some(((a as int) % (b as int)) as u64) },
        BinOp::Divide => if b == 0 { None } else { Some(((a as int) / (b as int)) as u64) },
    }
}

pub fn binary(op: BinOp, a: u64, b: u64) -> (r: Option<u64>)
    ensures r == bin_value(op, a, b),
{
    match op {
        BinOp::Or => Some((a != 0 || b != 0) as u64),
        BinOp::And => Some((a != 0 && b != 0) as u64),
        BinOp::Equal => Some((a == b) as u64),
        BinOp::NotEqual => Some((a != b) as u64),
        BinOp::GreaterEqual => Some((a >= b) as u64),
        BinOp::LessEqual => Some((a <= b) as u64),
        BinOp::Greater => Some((a > b) as u64),
        BinOp::Less => Some((a < b) as u64),
        BinOp::Add => { let x = a.wrapping_add(b); assert(Some(x) == bin_value(op,a,b)); Some(x) },
        BinOp::Subtract => { let x = a.wrapping_sub(b); assert(Some(x) == bin_value(op,a,b)); Some(x) },
        BinOp::Multiply => { let x = a.wrapping_mul(b); assert(Some(x) == bin_value(op,a,b)); Some(x) },
        BinOp::Remainder => a.checked_rem(b),
        BinOp::Divide => a.checked_div(b),
    }
}

// Caller consumes an entire nonempty decimal digit span. None propagates
// overflow across subsequent digits; no lexical pointer or TLS contract here.
pub fn decimal_step(prior: Option<u64>, digit: u8) -> (r: Option<u64>)
    requires digit <= 9,
    ensures match prior {
        None => r.is_none(),
        Some(v) => {
            let n = 10 * (v as int) + digit as int;
            r.is_some() == (n <= u64::MAX as int)
                && (r.is_some() ==> r.unwrap() as int == n)
        },
    },
{
    match prior {
        Some(v) => match v.checked_mul(10) {
            Some(s) => s.checked_add(u64::from(digit)),
            None => None,
        },
        None => None,
    }
}

// strtoul's exact ULONG_MAX is not overflow, but the grammar reserves that
// literal. Carry a distinct status to a future errno-setting wrapper.
pub fn finish_literal(accumulated: Option<u64>) -> (r: Literal)
    ensures match (accumulated, r) {
        (None, Literal::Overflow) => true,
        (Some(v), Literal::ReservedMax) => v == u64::MAX,
        (Some(v), Literal::Value(x)) => x == v && v != u64::MAX,
        _ => false,
    },
{
    match accumulated {
        None => Literal::Overflow,
        Some(u64::MAX) => Literal::ReservedMax,
        Some(v) => Literal::Value(v),
    }
}
}
