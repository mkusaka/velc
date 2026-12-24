#![no_std]
mod auxv;
#[path = "../../velc-thread/src/cancel_state.rs"]
mod cancel_state;
mod dynamic_tls;
mod environment;
mod exit_plan;
#[path = "lib.rs"]
mod runtime;
mod startup_checks;
