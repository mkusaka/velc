use core::ffi::{c_char, c_int};
use velc_net::protocol::ProtoEnt;

/// # Safety
/// The non-reentrant protocol APIs and borrowed result objects must be
/// externally serialized. Optional stayopen is ignored by this profile.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setprotoent(_stayopen: i32) {
    unsafe { velc_net::protocol::setprotoent(_stayopen) }
}

/// # Safety
/// The non-reentrant protocol APIs and borrowed results require serialization.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn endprotoent() {
    unsafe { velc_net::protocol::endprotoent() }
}

/// # Safety
/// Calls and subsequent use of the borrowed record must be serialized.
/// The string in the record is read-only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getprotoent() -> *mut ProtoEnt {
    unsafe { velc_net::protocol::getprotoent() }
}

/// # Safety
/// Name is a readable NUL-terminated string; borrowed protocol API storage
/// is externally serialized as in getprotoent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getprotobyname(name: *const c_char) -> *mut ProtoEnt {
    unsafe { velc_net::protocol::getprotobyname(name) }
}

/// # Safety
/// Borrowed protocol API storage is externally serialized as in getprotoent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getprotobynumber(id: i32) -> *mut ProtoEnt {
    unsafe { velc_net::protocol::getprotobynumber(id) }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __h_errno_location() -> *mut c_int {
    velc_base::raw::h_errno_location()
}
