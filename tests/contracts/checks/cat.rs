//! hooks: cat crates/velc-cat/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(cat_errno, 5000, |d| {
    let v = d.number() as i32;
    e(v);
    ensure!(crate::pbt::errno() == v && err() == v);
});

check!(cat_files, 2000, |d| {
    ensure!(open_file(&Text::bytes(c"/proc/self/nothing".as_ptr().cast())).is_none() && err() == 2);
    let Some(dir) = open_file(&Text::bytes(c"/".as_ptr().cast())) else { return Outcome::Bad(line!()) };
    // A new descriptor that does not survive exec.
    ensure!(c::fcntl(dir, 1) == 1);
    ensure!(status(dir).is_some_and(|(mode, _)| mode & 0o170000 == 0o040000));

    d.fill(0);
    let n = d.size(0, 3000);
    let from = d.place(0, n, 1);
    let fd = file(slice::from_raw_parts(from, n));
    ensure!(status(fd).is_some_and(|(mode, len)| mode & 0o170000 == 0o100000 && len == n as i64));
    d.fill(1);
    let room = d.size(0, 4000);
    let to = d.place(1, room, 1);
    d.remember();
    let r = fill(fd, slice::from_raw_parts_mut(to, room));
    let r = usize::try_from(r).unwrap_or(usize::MAX);
    ensure!(r == n.min(room) && (0..r).all(|i| *to.add(i) == *from.add(i)) && d.kept(to, r));
    for f in [dir, fd] {
        close_file(f);
        ensure!(c::fcntl(f, 1) == -1 && status(f).is_none());
        ensure!(fill(f, slice::from_raw_parts_mut(to, room)) == -1 && err() == 9);
    }
});

check!(cat_region, 2000, |d| {
    let n = d.size(0, 9000);
    let Some(mut region) = region(n) else { return Outcome::Bad(line!()) };
    let start = region.start;
    let body = region.body();
    ensure!(body.len() == n && body.iter().all(|b| *b == 0) && body.as_ptr() == start.add(PREFIX).cast_const());
    body.fill(7);
    let r = contents(start, ghost(), tracked());
    ensure!(r.len() == n && r.as_ptr() == start.add(PREFIX).cast_const() && r.iter().all(|b| *b == 7));
    ensure!(region.protect() == 0 && region.start == start && region.n == n);
    // Nobody can write there any more, not even the kernel, and the bytes are still the same.
    let fd = file(b"x");
    ensure!(c::read(fd, start, 1) == -1 && crate::pbt::errno() == 14);
    c::close(fd);
    ensure!(contents(start, ghost(), tracked()).iter().all(|b| *b == 7));
    region.unmap();
    ensure!((0..(n + PREFIX).div_ceil(4096)).all(|i| gone(start.add(4096 * i), 4096)));
});
