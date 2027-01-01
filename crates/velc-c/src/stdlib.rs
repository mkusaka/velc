use core::ffi::c_char;
use velc_base::{caller::Cells, environment};
use velc_misc::subopt;
use velc_os::rng;
use vstd::{prelude::*, raw_ptr::PointsTo};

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

const _: () = {
    assert!(size_of::<Ghost<int>>() == 0);
    assert!(size_of::<Ghost<Seq<int>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<*mut u8>>>() == 0);
    assert!(size_of::<Tracked<&mut Cells<u8>>>() == 0);
    assert!(size_of::<Tracked<&Cells<*mut u8>>>() == 0);
    assert!(size_of::<Tracked<&Map<int, &Cells<u8>>>>() == 0);
};

verus! {
/// # Safety
/// The caller lends the writable option string and separate cursor and output slots,
/// and shares the null-terminated key table and its (possibly repeated) strings.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getsubopt(
    opt: &mut *mut u8, keys: *const *mut u8, value: *mut *mut u8,
    Tracked(out): Tracked<&mut PointsTo<*mut u8>>,
    Ghost(n): Ghost<int>, Tracked(bytes): Tracked<&mut Cells<u8>>,
    Tracked(table): Tracked<&Cells<*mut u8>>, Ghost(lengths): Ghost<Seq<int>>,
    Tracked(names): Tracked<&Map<int, &Cells<u8>>>,
) -> (r: i32)
    requires old(out).ptr() == value, subopt::dictionary(keys, *table, lengths, *names),
        velc_base::caller::holds(*old(bytes), *old(opt), n + 1), velc_base::caller::ends(*old(bytes), n),
    ensures -1 <= r < lengths.len(), final(out).ptr() == value, final(out).is_init(),
        r == -1 ==> final(out).value()@.addr == 0,
        final(out).value()@.addr != 0 ==> (*old(opt))@.addr < final(out).value()@.addr <= (*old(opt))@.addr + n,
        (*old(opt))@.addr <= (*final(opt))@.addr <= (*old(opt))@.addr + n,
        velc_base::caller::holds(*final(bytes), *old(opt), n + 1),
        ({
            let p = *old(opt);
            let at = subopt::cut(velc_base::caller::content(*old(bytes), n));
            let token = velc_base::caller::content(*old(bytes), at);
            &&& subopt::separator(velc_base::caller::content(*old(bytes), n), at)
            &&& *final(opt) == p.with_addr((p@.addr + if at < n { at + 1 } else { n }) as usize)
            &&& velc_base::caller::ends(*final(bytes), at)
            &&& forall|j: int| 0 <= j <= n && j != at ==> #[trigger] final(bytes).map[j] == old(bytes).map[j]
            &&& forall|j: int| 0 <= j < lengths.len() && j <= i32::MAX && (r == -1 || j < r)
                ==> !#[trigger] subopt::hit(token, *names, lengths, j)
            &&& r >= 0 ==> subopt::hit(token, *names, lengths, r as int)
            &&& final(out).value() == if r >= 0 && lengths[r as int] < at {
                p.with_addr((p@.addr + lengths[r as int] + 1) as usize)
            } else { core::ptr::null_mut() }
        }),
{
    // SAFETY: the same loans and preconditions as the entry.
    unsafe { subopt::getsubopt(opt, keys, value, Tracked(out), Ghost(n), Tracked(bytes),
                               Tracked(table), Ghost(lengths), Tracked(names)) }
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn srand(seed: u32) {
    let Ghost(stored) = rng::srand(seed);
    assert(stored as int == (seed as int - 1) % 0x100000000);
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn rand() -> (r: i32)
    ensures 0 <= r <= i32::MAX,
{
    // No callbacks between this test and the store. Creation sets MODE before
    // the first peer runs; fork resets it in the child. Not signal-safe.
    rng::rand(velc_lock::threads::MODE.threaded())
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn rand_r(seed: &mut u32) -> (r: i32)
    ensures *final(seed) == rng::next32(*old(seed)), r == rng::tempered(*final(seed)) as int / 2,
{
    rng::rand_r(seed)
}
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
