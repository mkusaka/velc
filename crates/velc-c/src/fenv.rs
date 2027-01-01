//! fenv.h
use velc_bytes::environment::{self, Env};

#[cfg(target_arch = "x86_64")]
type Except = u16;
#[cfg(target_arch = "aarch64")]
type Except = u32;

#[cfg_attr(target_arch = "x86_64", inline(never))]
#[unsafe(no_mangle)]
pub extern "C" fn feclearexcept(mask: i32) -> i32 {
    environment::feclearexcept(mask)
}

#[cfg_attr(target_arch = "x86_64", inline(never))]
#[unsafe(no_mangle)]
pub extern "C" fn feraiseexcept(mask: i32) -> i32 {
    environment::feraiseexcept(mask)
}

#[cfg_attr(target_arch = "x86_64", inline(never))]
#[unsafe(no_mangle)]
pub extern "C" fn fetestexcept(mask: i32) -> i32 {
    environment::fetestexcept(mask)
}

#[cfg_attr(target_arch = "x86_64", inline(never))]
#[unsafe(no_mangle)]
pub extern "C" fn fegetround() -> i32 {
    environment::fegetround()
}

#[unsafe(no_mangle)]
pub extern "C" fn fesetround(m: i32) -> i32 {
    environment::fesetround(m)
}

#[unsafe(no_mangle)]
pub extern "C" fn __flt_rounds() -> i32 {
    environment::__flt_rounds()
}

#[unsafe(no_mangle)]
/// # Safety
/// The output must be a writable env object.
pub unsafe extern "C" fn fegetenv(env: *mut Env) -> i32 {
    unsafe { environment::fegetenv(env) }
}

#[cfg(target_arch = "x86_64")]
#[path = "fenv_x86_entry.rs"]
mod install;

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
/// # Safety
/// Input must be a valid captured env or FE_DFL_ENV.
pub unsafe extern "C" fn fesetenv(env: *const Env) -> i32 {
    unsafe { environment::fesetenv(env) }
}

#[unsafe(no_mangle)]
/// # Safety
/// The output must be a writable env object.
pub unsafe extern "C" fn feholdexcept(env: *mut Env) -> i32 {
    unsafe { environment::feholdexcept(env) }
}

#[unsafe(no_mangle)]
/// # Safety
/// Input must be a valid captured env or FE_DFL_ENV.
pub unsafe extern "C" fn feupdateenv(env: *const Env) -> i32 {
    unsafe { environment::feupdateenv(env) }
}

#[unsafe(no_mangle)]
/// # Safety
/// The output must be a writable fexcept_t object.
pub unsafe extern "C" fn fegetexceptflag(out: *mut Except, m: i32) -> i32 {
    unsafe { environment::fegetexceptflag(out, m) }
}

#[unsafe(no_mangle)]
/// # Safety
/// The input must be a valid readable fexcept_t object.
pub unsafe extern "C" fn fesetexceptflag(input: *const Except, m: i32) -> i32 {
    unsafe { environment::fesetexceptflag(input, m) }
}
