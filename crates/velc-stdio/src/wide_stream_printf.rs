//! Public variadic-wide FILE adapters. The sink is the real wide-oriented FILE;
//! locale selection and output are kept inside the ordinary native lock.
use super::*;
/// # Safety
/// Valid live FILE, wide format, and SysV va_list with corresponding caller-owned data.
#[unsafe(no_mangle)]
unsafe extern "C" fn vfwprintf(stream: *const c_void, fmt: *const i32, args: *const VaList) -> i32 {
    let _guard = unsafe { super::super::super::streams::stream_guard(stream) };
    let Some(session) = (unsafe { ws::formatted_session(stream) }) else {
        return -1;
    };
    let mut out = Out {
        target: Target::Stream(session.file),
        len: 0,
    };
    let rendered = wide_format(&mut out, fmt, &mut unsafe { args.read() });
    match rendered {
        Ok(n) if !session.failed() => n as i32,
        Ok(_) => -1,
        Err(e) => fail(e, -1),
    }
}
/// # Safety
/// Valid wide format and initialized SysV va_list with corresponding argument objects.
#[unsafe(no_mangle)]
unsafe extern "C" fn vwprintf(fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { vfwprintf(ptr::from_ref(&OUTPUT).cast(), fmt, args) }
}
