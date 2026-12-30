#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_thread::cancel_state;
mod dynamic_tls;
mod exit_plan;
#[path = "lib.rs"]
mod runtime;
mod startup_checks;
mod tls_above;

#[cfg(kani)]
#[path = "../../../verification/bounded/rt.rs"]
mod bounded;
