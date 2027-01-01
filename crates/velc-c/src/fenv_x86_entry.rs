//! The x86-64 environment install entry; Arm does not take an erased loan.
use velc_bytes::environment::{self, Env};
use vstd::prelude::*;
use vstd::raw_ptr::PointsTo;

verus! {

/// # Safety
/// Input must point to a readable, initialized `Env` or be `FE_DFL_ENV`.
/// The default case uses no loan. The proof does not promise fault-free install.
#[allow(improper_ctypes_definitions)] // The optional input loan is erased (U3).
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fesetenv(env: *const Env, Tracked(slot): Tracked<Option<&PointsTo<Env>>>) -> (r: i32)
    requires environment::fenv_input_x86(env, slot),
    ensures r == 0,
{
    let ghost expected = environment::fenv_image_x86(env, slot);
    // SAFETY: same conditional read loan as the C entry.
    let (r, Ghost(image)) = unsafe { environment::checked_fesetenv_x86(env, Tracked(slot)) };
    assert(image == expected);
    r
}

}
