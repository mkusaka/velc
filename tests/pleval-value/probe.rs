#![no_std]
#[path = "../../crates/velc-pleval/src/value.rs"]
mod value;

use value::{BinOp, Literal};

#[repr(C)]
pub struct Probe {
    pub value: u64,
    pub status: u64,
}

#[unsafe(no_mangle)]
pub extern "C" fn velc_pleval_test_binary(op: u32, a: u64, b: u64) -> Probe {
    let op = match op {
        0 => BinOp::Or,
        1 => BinOp::And,
        2 => BinOp::Equal,
        3 => BinOp::NotEqual,
        4 => BinOp::GreaterEqual,
        5 => BinOp::LessEqual,
        6 => BinOp::Greater,
        7 => BinOp::Less,
        8 => BinOp::Add,
        9 => BinOp::Subtract,
        10 => BinOp::Multiply,
        11 => BinOp::Remainder,
        12 => BinOp::Divide,
        _ => {
            return Probe {
                value: u64::MAX,
                status: 9,
            };
        }
    };
    match value::binary(op, a, b) {
        Some(value) => Probe { value, status: 0 },
        None => Probe {
            value: u64::MAX,
            status: 1,
        },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn velc_pleval_test_decimal(present: u32, prior: u64, digit: u8) -> Probe {
    // Test-only adapter: refuse values outside the proved digit domain.
    if digit > 9 {
        return Probe {
            value: u64::MAX,
            status: 9,
        };
    }
    match value::decimal_step((present != 0).then_some(prior), digit) {
        Some(value) => Probe { value, status: 0 },
        None => Probe {
            value: 0,
            status: 1,
        },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn velc_pleval_test_literal(present: u32, prior: u64) -> Probe {
    match value::finish_literal((present != 0).then_some(prior)) {
        Literal::Value(value) => Probe { value, status: 0 },
        Literal::ReservedMax => Probe {
            value: u64::MAX,
            status: 2,
        },
        Literal::Overflow => Probe {
            value: u64::MAX,
            status: 3,
        },
    }
}
