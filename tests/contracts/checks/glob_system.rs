//! hooks: glob crates/velc-glob/src/system.rs
use super::*;
use crate::pbt::*;

fn path(text: &[u8]) -> Path {
    let mut p = Path::new();
    p.write(0, text, false);
    p
}

check!(glob_errno, 5000, |d| {
    let (x, y) = (d.number() as i32, d.number() as i32);
    crate::pbt::set_errno(x);
    let mut e = Errno::new();
    ensure!(e.get() == x);
    e.set(y);
    ensure!(e.get() == y && crate::pbt::errno() == y);
});

check!(glob_directory, 500, |d| {
    ensure!(Dir::open(&path(b"/proc/self/nothing"), false).is_none() && crate::pbt::errno() == 2);
    // The second argument asks for the present directory, whatever the path is.
    let here = d.bool();
    let Some(mut dir) = Dir::open(&path(if here { b"/proc/self/nothing" } else { b"/proc/self" }), here) else {
        return Outcome::Bad(line!());
    };
    let (mut dots, mut stat) = (0, 0);
    while let Some((kind, name)) = dir.read() {
        let name = name.slice();
        ensure!(!name.is_empty() && name.len() < 256 && !name.contains(&b'/'));
        dots += i32::from(name == b"." && kind == 4);
        stat += i32::from(name == b"status" && kind == 8);
    }
    ensure!(dots == 1 && (here || stat == 1));
    dir.close();
});

check!(glob_pattern, 10000, |d| {
    const CASES: [(&[u8], &[u8], bool); 8] = [
        (b"", b"\0", true), (b"a*", b"abc\0", true), (b"a*", b"b\0", false), (b"?", b"x\0", true),
        (b"[a-c]x", b"bx\0", true), (b"[!a-c]x", b"bx\0", false), (b"*", b".x\0", true), (b"abc", b"abc\0", true),
    ];
    let (text, name, wanted) = d.pick(&CASES);
    // Nothing behind the slice is a part of the pattern, and it need not end.
    let p = d.place(0, text.len(), 1);
    core::ptr::copy_nonoverlapping(text.as_ptr(), p, text.len());
    let Some(pattern) = Pattern::new(core::slice::from_raw_parts(p, text.len())) else { return Outcome::Bad(line!()) };
    ensure!(pattern.matches(&Text::bytes(name.as_ptr()), 0) == wanted);
    pattern.free();
});

check!(glob_status, 1000, |d| {
    ensure!(mode(&path(b"/")).is_some_and(|m| m & 0o170000 == 0o040000));
    ensure!(mode(&path(b"/proc/self/status")).is_some_and(|m| m & 0o170000 == 0o100000));
    // A link to a file: `mode` follows it.
    ensure!(mode(&path(b"/proc/self/exe")).is_some_and(|m| m & 0o170000 == 0o100000) && there(&path(b"/proc/self/exe")));
    ensure!(mode(&path(b"/proc/self/nothing")).is_none() && !there(&path(b"/proc/self/nothing")));
    // A link to nothing: only `there` finds it.
    let mut fds = [0; 2];
    ensure!(c::pipe2(fds.as_mut_ptr(), 0x80000) == 0);
    let mut name = *b"/proc/self/fd/000";
    name[14] += (fds[0] / 100) as u8;
    name[15] += (fds[0] / 10 % 10) as u8;
    name[16] += (fds[0] % 10) as u8;
    let digits = if fds[0] > 99 { 14 } else if fds[0] > 9 { 15 } else { 16 };
    name.copy_within(digits.., 14);
    let name = &name[..14 + 17 - digits];
    ensure!(there(&path(name)) && mode(&path(name)).is_some_and(|m| m & 0o170000 == 0o010000));
    c::close(fds[0]);
    c::close(fds[1]);
    ensure!(!there(&path(name)));
});

static mut SEEN: (*const u8, i32, i32) = (core::ptr::null(), 0, 0);
unsafe extern "C" fn told(p: *const u8, e: i32) -> i32 {
    unsafe {
        SEEN.0 = p;
        SEEN.1 = e;
        SEEN.2
    }
}
check!(glob_handler, 5000, |d| {
    let (e, answer) = (d.number() as i32, d.number() as i32);
    SEEN.2 = answer;
    let p = path(b"x");
    ensure!(Handler(told).ask(&p, e) == answer && SEEN.0 == p.start().cast() && SEEN.1 == e);
});
