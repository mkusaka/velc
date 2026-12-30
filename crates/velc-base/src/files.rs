//! Caller side of the hidden bridge to `plain::open_path` for unmoved units.
use crate::linked;
#[cfg(verus_keep_ghost)]
use crate::words::terminated;

linked! { __velc_open_plain }
