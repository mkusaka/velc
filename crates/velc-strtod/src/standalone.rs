#![no_std]
#[cfg(target_arch = "x86_64")]
#[path = "lib.rs"]
mod float_parse;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[cfg(target_arch = "aarch64")]
#[path = "floatscan_aarch64.rs"]
mod floatscan;
mod limbs;
#[cfg(target_arch = "aarch64")]
mod numeral;
#[cfg(target_arch = "aarch64")]
mod scaled;
#[cfg(target_arch = "aarch64")]
#[allow(dead_code)]
#[path = "../../velc-quad/src/soft.rs"]
mod soft;
