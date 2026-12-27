//! hooks: ftw crates/velc-ftw/src/system.rs
use super::*;
use crate::pbt::*;

/// A path for the walk, from bytes with a zero at their end.
fn path_of(all: &[u8]) -> Path {
    Path::new(&all[..all.iter().position(|b| *b == 0).unwrap()])
}
/// An object at the end of a page or at the start of one.
unsafe fn room<'a>(d: &mut Draw) -> &'a mut Stat {
    d.fill(0);
    let at = d.place(0, size_of::<Stat>(), 8);
    d.remember();
    unsafe { &mut *at.cast() }
}

check!(error_word, 5000, |d| {
    let e = d.number() as i32;
    seterr(e);
    ensure!(errno_now() == e && err() == e);
});

check!(file_facts, 500, |d| {
    let f = Folder::new();
    let n = d.size(0, 100_000);
    let (own, link) = (f.name(1), f.name(2));
    f.put(1, n);
    let there = d.bool();
    c::symlink(if there { own.as_ptr() } else { c"/nothing/here".as_ptr().cast() }, link.as_ptr());
    let to = room(d);
    let at = (&raw const *to).cast::<u8>();
    for follow in [false, true] {
        ensure!(look(&path_of(&own), !follow, to) && to.mode == 0o100600 && to.remain[1] == n as u64 && to.nlink == 1);
    }
    let ino = to.ino;
    ensure!(look(&path_of(&link), true, to) && to.mode & 0o170000 == 0o120000 && to.ino != ino);
    put_errno(0);
    ensure!(look(&path_of(&link), false, to) == there);
    ensure!(if there { to.ino == ino && to.mode == 0o100600 } else { errno_now() == 2 });
    ensure!(look(&path_of(f.path()), true, to) && to.mode == 0o40700);
    ensure!(!look(&path_of(&f.name(3)), true, to) && errno_now() == 2);
    ensure!(!look(&path_of(b"\0"), false, to) && errno_now() == 2);
    ensure!(d.kept(at, size_of::<Stat>()));
});

check!(directory_stream, 500, |d| {
    let f = Folder::new();
    let some = d.raw();
    for k in 0..10 {
        if some >> k & 1 == 1 {
            f.put(k, 0);
        }
    }
    let Some(mut dir) = Dir::open(&path_of(f.path())) else { return Outcome::Bad(line!()) };
    let to = room(d);
    let at = (&raw const *to).cast::<u8>();
    let mut other = Stat::new();
    ensure!(dir.status(to) && look(&path_of(f.path()), true, &mut other));
    ensure!(to.ino == other.ino && to.dev == other.dev && to.mode == 0o40700 && d.kept(at, size_of::<Stat>()));
    // Every name once, and the place before each of them.
    let mut names = [0u8; 12];
    let mut places = [0i64; 12];
    let mut n = 0;
    loop {
        let place = dir.tell();
        let Some(name) = dir.read() else { break };
        ensure!(n < 12);
        names[n] = match name.slice() {
            b"." => b'.',
            b".." => b'/',
            [digit @ b'0'..=b'9'] => *digit,
            _ => return Outcome::Bad(line!()),
        };
        ensure!(!names[..n].contains(&names[n]));
        places[n] = place;
        n += 1;
    }
    ensure!(dir.read().is_none());
    let count = |k: u8| usize::from(names[..n].contains(&(b'0' + k)));
    ensure!((0..10).all(|k| count(k) == (some >> k & 1) as usize) && n == 2 + (some & 1023).count_ones() as usize);
    for _ in 0..3 {
        let k = d.size(0, n - 1);
        dir.seek(places[k]);
        ensure!(dir.tell() == places[k]);
        let first = dir.read().map(|t| t.slice().len());
        ensure!(first == Some(if names[k] == b'/' { 2 } else { 1 }));
        dir.seek(places[k]);
        ensure!(dir.read().is_some_and(|t| names[k] == b'/' || t.slice()[0] == names[k]));
    }
    let fd = dirfd(dir.0.as_ptr());
    ensure!(is_open(fd));
    dir.close();
    ensure!(!is_open(fd));
    f.put(1, 0);
    ensure!(Dir::open(&path_of(&f.name(1))).is_none() && errno_now() == 20);
    ensure!(Dir::open(&path_of(c"/nothing/here".to_bytes_with_nul())).is_none() && errno_now() == 2);
});

check!(current_directory, 500, |d| {
    let f = Folder::new();
    c::mkdir(f.name(5).as_ptr(), 0o700);
    ensure!(enter(&path_of(f.path())) && is_here(f.path()));
    let Some(here) = Here::new() else { return Outcome::Bad(line!()) };
    ensure!(c::fcntl(here.0, 1) == 1);
    ensure!(if d.bool() { enter_root() && is_here(b"/\0") } else { enter(&path_of(&f.name(5))) && is_here(&f.name(5)[..25]) });
    ensure!(!enter(&path_of(&f.name(6))) && errno_now() == 2 && !is_here(f.path()));
    ensure!(here.go_back() && is_here(f.path()));
    let fd = here.0;
    here.leave();
    ensure!(!is_open(fd) && enter_root() && is_here(b"/\0"));
});

static mut SEEN: (usize, usize, i32, i32, i32, u32) = (0, 0, 0, 0, 0, 0);
static mut ANSWER: i32 = 0;
unsafe extern "C" fn plain(path: *const c_char, m: *const c_void, typ: i32) -> i32 {
    unsafe {
        SEEN = (path as usize, m as usize, typ, 0, 0, SEEN.5 + 1);
        ANSWER
    }
}
unsafe extern "C" fn extended(path: *const c_char, m: *const c_void, typ: i32, more: *mut Ftw) -> i32 {
    unsafe {
        SEEN = (path as usize, m as usize, typ, (*more).base, (*more).level, SEEN.5 + 1);
        // The object belongs to the program for the time of the call.
        (*more).base = -1;
        (*more).level = -1;
        ANSWER
    }
}

check!(caller_function, 5000, |d| {
    let path = path_of(b"/some/name\0");
    let m = Stat::new();
    let (typ, base, level) = (d.number() as i32, d.size(0, 10) as i32, d.number() as i32);
    ANSWER = d.number() as i32;
    SEEN = (0, 0, 0, 0, 0, 0);
    let (p, at) = (path.start() as usize, (&raw const m) as usize);
    ensure!(Callback(Kind::Plain(plain)).visit(&path, &m, typ, base, level) == ANSWER && SEEN == (p, at, typ, 0, 0, 1));
    ensure!(Callback(Kind::Extended(extended)).visit(&path, &m, typ, base, level) == ANSWER);
    ensure!(SEEN == (p, at, typ, base, level, 2));
});
