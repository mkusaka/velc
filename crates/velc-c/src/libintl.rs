use core::ffi::{c_char, c_void};

core::arch::global_asm!(".hidden __velc_mo_translation");

/// Gives the size without the zero that ends the translation.
///
/// # Safety
/// The data and key spans must be live, read-only objects, with an independent writable size output.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_mo_translation(
    data: *const u8,
    size: usize,
    key: *const u8,
    key_size: usize,
    out: *mut usize,
) -> *const u8 {
    unsafe { velc_text::mo::translation(data, size, key, key_size, out) }
}

/// # Safety
/// The data is a live immutable byte object of size bytes; key is a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __mo_lookup(
    data: *const c_void,
    size: usize,
    key: *const c_char,
) -> *const c_char {
    unsafe { velc_text::mo::lookup(data, size, key) }
}
