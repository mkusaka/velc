//! hooks: ldso crates/velc-ldso/src/mapping.rs
use super::*;
use crate::pbt::*;
use core::slice;

check!(loader_reads, 3000, |d| {
    d.fill(0);
    let size = d.size(0, 2000);
    let text = slice::from_raw_parts(d.place(0, size, 1), size);
    let fd = file(text);
    ensure!(file_size(fd) == Some(size));
    let head = d.place(1, HEAD, 1);
    d.remember();
    let r = read_head(fd, &mut *head.cast::<[u8; HEAD]>());
    ensure!(r == size.min(HEAD) as isize && (0..r as usize).all(|i| *head.add(i) == text[i]) && d.kept(head, r as usize));
    let len = d.size(0, 500);
    let from = d.size(0, len);
    let to = d.place(1, len, 1);
    let left = size - r as usize;
    d.remember();
    let r2 = read_on(fd, slice::from_raw_parts_mut(to, len), from);
    ensure!(r2 == left.min(len - from) as isize && d.kept(to.add(from), r2 as usize));
    ensure!((0..r2 as usize).all(|i| *to.add(from + i) == text[r as usize + i]));
    let (n, place) = (d.size(0, len - from), d.size(0, 2100));
    d.remember();
    let r3 = read_at(fd, slice::from_raw_parts_mut(to, len), from, n, place);
    ensure!(r3 == size.saturating_sub(place).min(n) as isize && d.kept(to.add(from), r3 as usize));
    ensure!((0..r3 as usize).all(|i| *to.add(from + i) == text[place + i]));
    // The same file by a path. The bytes behind the path are not read.
    let mut name = [b'0' + (fd / 100) as u8, b'0' + (fd / 10 % 10) as u8, b'0' + (fd % 10) as u8];
    let zeros = if fd < 10 { 2 } else if fd < 100 { 1 } else { 0 };
    let room = d.size(18, 60);
    let path = d.place(1, room, 1);
    let used = slice::from_raw_parts_mut(path, room);
    let n = super::super::paths::join(b"/proc/self/fd", &name[zeros..], used).unwrap_or(0);
    let same = open(&Path::new(used, n).unwrap());
    ensure!(same >= 0 && same != fd && file_size(same) == Some(size));
    c::close(same);
    name[2] = b'x';
    let n = super::super::paths::join(b"/proc/self/fd", &name, used).unwrap_or(0);
    ensure!(open(&Path::new(used, n).unwrap()) < 0 && last_error() == 2);
    // The path of this program, as far as there is room for it.
    let room = d.size(1, 300);
    let out = d.place(1, room, 1);
    d.remember();
    let n = program_path(slice::from_raw_parts_mut(out, room));
    ensure!(n > 0 && n as usize <= room && *out == b'/' && d.kept(out, n as usize));
    c::close(fd);
    ensure!(file_size(fd).is_none() && last_error() == 9 && read_on(fd, slice::from_raw_parts_mut(to, len), 0) == -1);
    // A file ends before its program headers, or cannot be read any more when they are. More than 16
    // of them get memory of their own.
    let count = d.size(1, 60);
    let mut text = [0u8; FILE];
    (text[16], text[32], text[54], text[56]) = (3, FILE as u8, 56, count as u8);
    let fd = file(&text);
    let (mut buf, mut table, mut survey, mut spans) = ([0; HEAD], [0; 60 * 56], Survey::NONE, machine::no_spans());
    let begun = start(fd, &mut buf);
    ensure!(begun.is_ok());
    if let Ok(begun) = begun {
        let size = count * 56;
        ensure!(begun.table_size() == size);
        ensure!(matches!(map(fd, &begun, &mut buf, Some(&mut table[..size]), 4096, &mut survey, &mut spans), Err(8)));
        c::close(fd);
        ensure!(matches!(map(fd, &begun, &mut buf, Some(&mut table[..size]), 4096, &mut survey, &mut spans), Err(9)));
    }
});

check!(loader_pages, 2000, |d| {
    let text = [7u8; 5000];
    let fd = file(&text);
    let len = 4096 * d.size(1, 5);
    let (at, _) = reserve(0, len, 3, fd, 0, ghost());
    ensure!(at != usize::MAX && at % 4096 == 0 && at.checked_add(len).is_some());
    let p = ptr::with_exposed_provenance_mut::<u8>(at);
    ensure!((0..4096).all(|i| *p.add(i) == 7) && !gone(p, len));
    // Its last page becomes another one, with zeros.
    let last = at + len - 4096;
    ensure!(replace(last, 4096, 3, 0x32, -1, 0, tracked()) && word(last, tracked()) == 0);
    let i = d.size(0, 4088);
    let q = p.add(len - 4096 + i);
    q.cast::<usize>().write_unaligned(0x0102_0304_0506_0708);
    ensure!(word(q.addr(), tracked()) == 0x0102_0304_0506_0708);
    let n = d.size(0, 8);
    clear(q.addr(), n, tracked());
    ensure!((0..8).all(|k| *q.add(k) == if k < n { 0 } else { 8 - k as u8 }));
    ensure!(!replace(last + 1, 4096, 3, 0x32, -1, 0, tracked()));
    unmap(at, len, tracked());
    ensure!((0..len / 4096).all(|i| gone(p.add(4096 * i), 4096)) && !open_up(at, len, tracked()));
    c::close(fd);
    ensure!(reserve(0, len, 3, fd, 0, ghost()).0 == usize::MAX);
    // Pages of a file that nobody may write, until they are opened. The kernel refuses that where
    // /dev is mounted without the right to execute, and then the answer has to say so.
    let (at, _) = reserve(0, len, 1, zeros(), 0, ghost());
    let (other, _) = reserve(0, len, 1, zeros(), 0, ghost());
    ensure!(at != usize::MAX && other != usize::MAX);
    let allowed = mprotect(other, len, 7) == 0;
    ensure!(open_up(at, len, tracked()) == allowed && (allowed || last_error() == 13));
    if allowed {
        ptr::with_exposed_provenance_mut::<u8>(at).write(1);
    }
    // Pages without a file can be opened everywhere.
    ensure!(replace(at, len, 1, 0x32, -1, 0, tracked()) && open_up(at, len, tracked()));
    for i in 0..len / 4096 {
        ptr::with_exposed_provenance_mut::<u8>(at + 4096 * i).write(1);
    }
    unmap(at, len, tracked());
    unmap(other, len, tracked());
});

/// A file that has zeros without an end, opened once.
fn zeros() -> i32 {
    static mut FD: i32 = -1;
    unsafe {
        if FD < 0 {
            FD = c::open(c"/dev/zero".as_ptr().cast(), 0);
        }
        FD
    }
}
