#![no_std]
#[path = "../../crates/velc-pleval/src/grammar.rs"]
mod grammar;
#[path = "../../crates/velc-pleval/src/value.rs"]
mod value;

include!(env!("VELC_PLEVAL_GRAMMAR_CASES"));

#[repr(C)]
pub struct Report {
    pub value: u64,
    pub at: usize,
    pub reductions: usize,
    pub rejected: u64,
}

// The C fixture selects an index. No raw pointer or cross-ABI slice.
#[unsafe(no_mangle)]
pub extern "C" fn velc_pleval_test_grammar(index: usize, n: u64) -> Report {
    let result = CASES.get(index).map(|s| grammar::evaluate(s, n));
    match result {
        Some(Ok(p)) => Report {
            value: p.value,
            at: p.at,
            reductions: p.reductions,
            rejected: 0,
        },
        _ => Report {
            value: 0,
            at: 0,
            reductions: 0,
            rejected: 1,
        },
    }
}
