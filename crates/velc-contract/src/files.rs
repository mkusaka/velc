//! The runtime's own `open`, which is no cancellation point, for a unit that needs it.
#[allow(clippy::duplicate_mod)] // Macros only, for each file that needs them.
#[macro_use]
#[path = "lib.rs"]
mod contracts;
#[path = "words.rs"]
mod words;
#[cfg(verus_keep_ghost)]
use words::terminated;

linked! { __velc_open_plain }
