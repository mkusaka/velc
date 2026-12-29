use core::ffi::c_char;
use velc_base::environment;
use velc_os::rng;

/// # Safety
/// The name and the live environ vector must contain stable, terminated C
/// strings. As in C, replacement of environ must be serialized with lookup.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getenv(name: *const c_char) -> *mut c_char {
    // SAFETY: the contract.
    unsafe { environment::getenv(name) }
}

/// # Safety
/// Same C contract as getenv. Startup decides whether the process runs with
/// AT_SECURE or changed credentials.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.secure_getenv")]
pub unsafe extern "C" fn secure_getenv(name: *const c_char) -> *mut c_char {
    // SAFETY: the contract.
    unsafe { environment::secure_getenv(name) }
}

/// # Safety
/// Input is a writable C string, keys a readable NULL-terminated pointer
/// array of readable C strings, and opt/value writable pointer slots.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getsubopt(
    opt: *mut *mut c_char,
    keys: *const *mut c_char,
    value: *mut *mut c_char,
) -> i32 {
    unsafe { velc_misc::subopt::getsubopt(opt, keys, value) }
}

#[unsafe(no_mangle)]
pub extern "C" fn srand(seed: u32) {
    rng::srand(seed)
}

#[unsafe(no_mangle)]
pub extern "C" fn rand() -> i32 {
    rng::rand()
}

/// # Safety
/// `seed` must refer to one aligned initialized writable unsigned,
/// exclusively accessed by the caller for this invocation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rand_r(seed: *mut u32) -> i32 {
    unsafe { rng::rand_r(seed) }
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn drand48() -> f64 {
    unsafe { rng::drand48() }
}

/// # Safety
/// Caller supplies three initialized exclusive aligned words and serializes
/// against changes to the global rand48 parameters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn erand48(p: *mut u16) -> f64 {
    unsafe { rng::erand48(p) }
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lrand48() -> i64 {
    unsafe { rng::lrand48() }
}

/// # Safety
/// Caller supplies three initialized exclusive aligned words and serializes
/// against changes to the global rand48 parameters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nrand48(p: *mut u16) -> i64 {
    unsafe { rng::nrand48(p) }
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mrand48() -> i64 {
    unsafe { rng::mrand48() }
}

/// # Safety
/// Caller supplies three initialized exclusive aligned words and serializes
/// against changes to the global rand48 parameters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jrand48(p: *mut u16) -> i64 {
    unsafe { rng::jrand48(p) }
}

/// # Safety
/// Caller supplies three initialized aligned readable words and serializes
/// all accesses to global state and the previous-state buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn seed48(p: *const u16) -> *mut u16 {
    unsafe { rng::seed48(p) }
}

/// # Safety
/// Caller serializes global rand48 state access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn srand48(seed: i64) {
    unsafe { rng::srand48(seed) }
}

/// # Safety
/// Caller supplies seven readable aligned words and serializes global access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lcong48(p: *const u16) {
    unsafe { rng::lcong48(p) }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/rng.rs"]
mod bounded;
