//! musl legacy resolver compatibility state. Native lookup never consumes it.
use core::mem::{align_of, size_of};

/// Opaque storage of the Linux x86-64 LP64 C struct __res_state. The SDK
/// declares its real fields, bitfields and union; Rust only exposes a pointer.
#[repr(C, align(8))]
pub struct LegacyResolverState {
    bytes: [u8; 568],
}
const _: () = assert!(size_of::<LegacyResolverState>() == 568);
const _: () = assert!(align_of::<LegacyResolverState>() == 8);

static mut RES_STATE: LegacyResolverState = LegacyResolverState { bytes: [0; 568] };

/// C callers own synchronization of accesses through this shared pointer.
#[unsafe(no_mangle)]
pub extern "C" fn __res_state() -> *mut LegacyResolverState {
    &raw mut RES_STATE
}

/// The pinned reference does not initialize or consult this legacy state.
#[unsafe(no_mangle)]
pub extern "C" fn res_init() -> i32 {
    0
}
