#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod buffer;
mod buffer_math;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod compat_cvt;
#[path = "../../velc-contract/src/files.rs"]
mod files;
#[cfg(target_arch = "aarch64")]
mod float128;
mod float80_decimal;
mod float_fmt;
mod fmtmsg;
mod format_grammar;
mod fragments;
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

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
