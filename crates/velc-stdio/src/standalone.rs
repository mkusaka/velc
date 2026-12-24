#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod buffer_math;
mod compat_cvt;
mod float80_decimal;
mod float_fmt;
mod fmtmsg;
mod format_grammar;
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
