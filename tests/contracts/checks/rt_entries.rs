//! hooks: velc-base crates/velc-base/src/plain.rs
use super::*;
use crate::pbt::*;

check!(open_named_file, 500, |d| {
    let f = Folder::new();
    let name = f.name(1);
    let path = name.as_ptr().cast();
    put_errno(77);
    ensure!(open_path(path, 0, 0) == -1 && errno_now() == 2);
    let cloexec = d.pick(&[0, 0x80000]);
    // No bit that the mask of the process could take away.
    let mode = 0o400 | d.pick(&[0, 0o200, 0o100]);
    let fd = open_path(path, 0o102 | cloexec, mode);
    ensure!(fd >= 0 && c::fcntl(fd, 1) == i32::from(cloexec != 0) && c::write(fd, b"abc".as_ptr(), 3) == 3);
    ensure!(c::close(fd) == 0);
    put_errno(0);
    ensure!(open_path(path, 0o302, 0o600) == -1 && errno_now() == 17);
    // The call alone, and the flag of its descriptor.
    let raw = open_call(path, &checks::open_args(None, path as usize, 0, 0));
    ensure!(raw < 1000 && c::fcntl(raw as i32, 1) == 0);
    close_on_exec(raw);
    ensure!(c::fcntl(raw as i32, 1) == 1 && c::close(raw as i32) == 0);
    let fd = open_path(path, cloexec, 0);
    let mut back = [0u8; 4];
    ensure!(fd >= 0 && c::read(fd, back.as_mut_ptr(), 4) == 3 && back == *b"abc\0");
    // statx: the mode is at 28.
    let mut all = [0u16; 128];
    ensure!(c::syscall(if cfg!(target_arch = "x86_64") { 332 } else { 291 }, -100i64, name.as_ptr(), 0i64, 0x7ffi64, all.as_mut_ptr()) == 0);
    ensure!(u32::from(all[14]) == 0o100000 | mode && c::close(fd) == 0);
});
