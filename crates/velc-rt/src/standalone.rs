#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
#[macro_use]
#[path = "../../velc-contract/src/lib.rs"]
mod contracts;
#[path = "../../velc-thread/src/cancel_state.rs"]
mod cancel_state;
mod dynamic_tls;
mod exit_plan;
#[path = "lib.rs"]
mod runtime;
mod startup_checks;
mod tls_above;
#[cfg(verus_keep_ghost)]
use velc_base::words;

#[cfg(kani)]
#[path = "../../../verification/bounded/rt.rs"]
mod bounded;
