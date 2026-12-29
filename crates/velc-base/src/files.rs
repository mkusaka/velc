//! The runtime's own `open`, which is no cancellation point, for a unit that needs it.
use crate::linked;
#[cfg(verus_keep_ghost)]
use crate::words::terminated;

linked! { __velc_open_plain }
