#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
mod assert;
mod buffer;
mod buffer_math;
use velc_base::caller;
mod compat_cvt;
use velc_base::files;
#[cfg(target_arch = "aarch64")]
#[allow(dead_code)]
#[path = "../../velc-string/src/block_aarch64.rs"]
mod block;
#[cfg(target_arch = "x86_64")]
#[allow(dead_code)]
#[path = "../../velc-string/src/block_x86_64.rs"]
mod block;
#[cfg(target_arch = "aarch64")]
mod float128;
mod float80_decimal;
mod float_fmt;
mod fmtmsg;
mod format_grammar;
mod fragments;
#[cfg(target_arch = "aarch64")]
#[allow(dead_code)]
#[path = "../../velc-ffi/src/lanes.rs"]
mod lanes;
#[cfg(target_arch = "x86_64")]
#[allow(dead_code)]
#[path = "../../velc-ffi/src/lanes_x86_64.rs"]
mod lanes;
#[path = "../../velc-string/src/length.rs"]
mod length;
mod lines_math;
mod output_bounds;
mod print_owned;
mod reads;
mod seek_math;
mod sink;
mod stdio;
mod stream_lock;
mod streams;
mod syslog;
mod vararg_verified;
