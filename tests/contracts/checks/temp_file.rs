//! hooks: temp crates/velc-temp/src/tempfile.rs
use super::*;
use crate::pbt::*;

check!(temp_errno, 5000, |d| {
    let e = d.number() as i32;
    ensure!(super::errno(e) == -1 && errno_now() == e && last_errno() == e);
});

check!(temp_template, 20000, |d| {
    let (p, n) = some_string(d, 0, 300);
    d.remember();
    let r = writable(p.cast());
    ensure!(r.as_mut_ptr() == p && r.len() == n + 1 && r[n] == 0 && d.kept(p, 0));
    r.fill(7);
    ensure!(d.kept(p, n + 1));
});

check!(temp_attempt, 500, |d| {
    let f = Folder::new();
    let name = f.name(d.size(0, 9));
    let mut at = Folder::path(&f).len() + 2;
    // Zeros behind the string change nothing.
    at = d.size(at, 40);
    unsafe extern "C" {
        fn umask(mask: u32) -> u32;
    }
    let old = umask(0);
    let dir = d.bool();
    let kind = if dir { Create::Dir } else { Create::File(0o302 | d.pick(&[0, 0x80000, 0o2000])) };
    let r = attempt(&name[..at], &kind);
    umask(old);
    let mut all = [0u16; 128];
    let nr = if cfg!(target_arch = "x86_64") { 332 } else { 291 };
    ensure!(c::syscall(nr, -100i64, name.as_ptr(), 0i64, 0x7ffi64, all.as_mut_ptr()) == 0);
    ensure!(if dir { r == 0 && all[14] == 0o40700 } else { r >= 0 && all[14] == 0o100600 });
    if let Create::File(flags) = kind {
        ensure!((c::fcntl(r, 1) == 1) == (flags & 0x80000 != 0) && (c::fcntl(r, 3) & 0o2000 != 0) == (flags & 0o2000 != 0));
        ensure!(c::write(r, b"x".as_ptr(), 1) == 1);
        c::close(r);
    }
    // The name is not new any more.
    ensure!(attempt(&name[..at], &kind) == -1 && errno_now() == 17);
    ensure!(attempt(c"/nothing/here".to_bytes_with_nul(), &kind) == -1 && errno_now() == 2);
});
