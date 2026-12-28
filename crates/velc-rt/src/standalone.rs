#![no_std]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
mod auxv;
#[macro_use]
#[path = "../../velc-contract/src/lib.rs"]
mod contracts;
#[path = "../../velc-thread/src/cancel_state.rs"]
mod cancel_state;
mod dynamic_tls;
mod environment;
mod exit_plan;
#[path = "lib.rs"]
mod runtime;
mod startup_checks;
mod tls_above;
#[path = "../../velc-contract/src/words.rs"]
mod words;

#[cfg(kani)]
#[path = "../../../verification/bounded/rt.rs"]
mod bounded;
