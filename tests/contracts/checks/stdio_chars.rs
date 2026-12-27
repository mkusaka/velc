//! hooks: stdio crates/velc-stdio/src/output_bounds.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn fmemopen(at: *mut u8, n: usize, mode: *const u8) -> *mut File;
    fn fclose(f: *mut File) -> i32;
}
check!(stdio_character, 3000, |d| {
    d.fill(0);
    let n = d.size(1, 60);
    let p = d.place(0, n, 1);
    let f = fmemopen(p, n, c"r".as_ptr().cast());
    ensure!(!f.is_null());
    ensure!((0..n).all(|i| read_char(&*f) == (*p.add(i) as i32, false)) && read_char(&*f) == (-1, true));
    ensure!(core::ptr::eq(buffer_of(&*f), (*f).buffer()));
    fclose(f);
});
