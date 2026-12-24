#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod checks;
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
