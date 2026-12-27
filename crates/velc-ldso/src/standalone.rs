#![no_std]
//! The dynamic linker of the native runtime: program interpreter, `ldd`,
//! dlopen and object queries. It is linked into `libc.so` only.
mod api;
#[cfg(target_arch = "x86_64")]
mod audit;
#[path = "../../velc-contract/src/files.rs"]
mod files;
mod load;
mod lookup;
#[cfg(target_arch = "aarch64")]
#[path = "machine_aarch64.rs"]
mod machine;
#[cfg(target_arch = "x86_64")]
#[path = "machine_x86_64.rs"]
mod machine;
mod mapping;
mod memory;
mod object;
mod paths;
mod plan;
mod records;
mod reloc;
mod relr;
mod run;
mod shelf;
mod start;
mod state;
mod stores;
mod tables;
