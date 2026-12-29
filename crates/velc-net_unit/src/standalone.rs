#![no_std]
// Verus reasons over explicit branches and indices.
#![allow(
    clippy::collapsible_if,
    clippy::len_zero,
    clippy::manual_range_contains
)]
// `c_char` is signed on one of the two architectures only.
#![allow(clippy::unnecessary_cast)]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
mod checks;
use velc_base::errno;
mod ether;
mod ether_checked;
mod ip;
mod legacy;
mod query;
mod sockets;
mod sockmark;
mod wire;
mod wire_comp;
mod wire_names;
mod wire_records;

#[cfg(kani)]
#[path = "../../../verification/bounded/net_unit.rs"]
mod bounded;
