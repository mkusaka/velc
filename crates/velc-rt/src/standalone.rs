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
#[cfg(target_arch = "aarch64")]
mod tls_above;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/rt.rs"]
mod bounded;
