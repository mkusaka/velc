#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod buffer_math;
mod compat_cvt;
#[cfg(target_arch = "aarch64")]
mod float128;
mod float80_decimal;
mod float_fmt;
mod fmtmsg;
mod format_grammar;
mod fragments;
mod io_verified;
mod lines_math;
mod output_bounds;
mod print_owned;
mod readbuf_math;
mod seek_math;
mod stdio;
mod stream_lock;
mod streams;
mod syslog;
mod vararg_verified;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
