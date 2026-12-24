//! Wide formatted output to streams.
use super::*;
/// # Safety
/// A live FILE, a valid wide format and its arguments.
#[unsafe(no_mangle)]
unsafe extern "C" fn vfwprintf(stream: *const c_void, fmt: *const i32, args: *const VaList) -> i32 {
    let (f, _guard) = unsafe { super::super::super::streams::locked(stream) };
    ws::formatted_wide(f, || {
        let mut out = Out {
            target: Target::Stream(f),
            len: 0,
        };
        match wide_format(&mut out, fmt, &mut unsafe { args.read() }) {
            Ok(n) => n as i32,
            Err(e) => fail(e, -1),
        }
    })
}
/// # Safety
/// A valid wide format and its arguments.
#[unsafe(no_mangle)]
unsafe extern "C" fn vwprintf(fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { vfwprintf(ptr::from_ref(&OUTPUT).cast(), fmt, args) }
}
