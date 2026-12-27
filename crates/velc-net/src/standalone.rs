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
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod checks;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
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

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/net.rs"]
mod bounded;
