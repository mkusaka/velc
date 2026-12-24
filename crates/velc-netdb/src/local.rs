//! The services database reader shared by every service lookup.
use core::ffi::c_char;
use core::ffi::{CStr, c_void};

const SERVICES: &CStr = c"/etc/services";
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn __errno_location() -> *mut i32;
}
#[inline(always)]
fn errno() -> i32 {
    unsafe { __errno_location().read() }
}
struct Fd(i32);
impl Drop for Fd {
    #[inline(always)]
    fn drop(&mut self) {
        let saved = errno();
        unsafe {
            close(self.0);
            __errno_location().write(saved);
        }
    }
}
// Records are the fragments that musl's fgets(128) yields, so an overlong line
// is several records.
pub(super) fn service_fragments(mut visit: impl FnMut(&mut [u8; 128]) -> bool) -> Result<(), i32> {
    let fd = unsafe { open(SERVICES.as_ptr(), 0o2000000) };
    if fd < 0 {
        return Err(errno());
    }
    let fd = Fd(fd);
    let mut block = [0u8; 1024];
    let mut at = 0;
    let mut end = 0;
    let mut line = [0u8; 128];
    let mut used = 0;
    loop {
        if at == end {
            let r = unsafe { read(fd.0, block.as_mut_ptr().cast(), block.len()) };
            if r <= 0 {
                if r == 0
                    && used != 0
                    && let Some(slot) = line.get_mut(used)
                {
                    *slot = 0;
                    visit(&mut line);
                }
                return Ok(());
            }
            at = 0;
            end = r as usize;
        }
        let Some(&byte) = block.get(at) else {
            return Ok(());
        };
        at += 1;
        let Some(slot) = line.get_mut(used) else {
            return Ok(());
        };
        *slot = byte;
        used += 1;
        if used == 127 || byte == b'\n' {
            let Some(slot) = line.get_mut(used) else {
                return Ok(());
            };
            *slot = 0;
            if visit(&mut line) {
                return Ok(());
            }
            used = 0;
        }
    }
}
