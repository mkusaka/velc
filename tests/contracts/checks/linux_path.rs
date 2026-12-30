//! hooks: linux crates/velc-linux/src/path.rs
use super::*;
use crate::pbt::*;

check!(path_buffers, 5000, |d| {
    // `part`, `put`, `place`, `shift` and `fill` on an array that ends with a page.
    const N: usize = 300;
    d.fill(0);
    d.fill(1);
    let (base, other) = (d.place(0, N, 1), d.place(1, N, 1));
    let (from, k) = (d.size(0, N), d.size(0, N));
    let n = d.size(0, N - from.max(k));
    d.remember();
    let buf = &mut *base.cast::<[u8; N]>();
    let read = part(buf, from, from + n);
    ensure!(read.as_ptr() == base.add(from) && read.len() == n);
    match d.size(0, 3) {
        0 => {
            if k < N {
                put(buf, k, 7);
                ensure!(buf[k] == 7 && d.kept(base.add(k), 1));
            }
        }
        1 => {
            let text = core::slice::from_raw_parts(other.add(from), n);
            place(buf, k, text);
            ensure!((0..n).all(|i| buf[k + i] == text[i]) && d.kept(base.add(k), n));
        }
        2 => {
            shift(buf, from, k, n);
            ensure!((0..n).all(|i| buf[k + i] == d.was(base.add(from + i))) && d.kept(base.add(k), n));
        }
        _ => {
            let text = core::slice::from_raw_parts(other.add(from), n);
            fill(base.add(k), text, tracked());
            ensure!((0..n).all(|i| *base.add(k + i) == text[i]) && d.kept(base.add(k), n));
        }
    }
});

check!(path_names, 3000, |d| {
    let (text, n) = some_string(d, 0, 6000);
    let name = named(text.cast());
    ensure!(name.as_ptr() == text && name.len() == n.min(PATH_MAX));
});

check!(path_calls, 1000, |d| {
    let mut folder = Folder::new();
    let here = folder.path();
    ensure!(c::chdir(here.as_ptr()) == 0);
    let whole = here.iter().position(|b| *b == 0).unwrap_or(0) + 1;
    let n = d.size(1, 60);
    d.fill(0);
    let base = d.place(0, n, 1);
    d.remember();
    let mut room = Room::new(base, n);
    let r = ask_directory(&mut room);
    if n < whole {
        ensure!(checks::error(r) == 34 && d.kept(base, 0));
    } else {
        ensure!(r == whole && d.kept(base, whole) && (0..whole).all(|i| *base.add(i) == here[i]));
    }
    // A link of `length` bytes and a buffer with `space`.
    let (length, space) = (d.size(1, 200), d.size(0, 300));
    let mut target = [b'x'; 201];
    target[length] = 0;
    let mut path = [0u8; PATH_MAX];
    path[0] = b'0';
    ensure!(c::symlink(target.as_ptr(), path.as_ptr()) == 0);
    let mut to = [9u8; ROOM];
    let r = read_link(&path[..d.size(2, PATH_MAX)], ghost(), &mut to, space);
    let none = read_link(&[0; PATH_MAX], ghost(), &mut [0; ROOM], space);
    c::unlink(path.as_ptr());
    ensure!(checks::error(none) == if space == 0 { 22 } else { 2 });
    if space == 0 {
        ensure!(checks::error(r) == 22);
    } else {
        let got = length.min(space);
        ensure!(r == got && (0..got).all(|i| to[i] == b'x') && to[got..].iter().all(|b| *b == 9));
    }
});
