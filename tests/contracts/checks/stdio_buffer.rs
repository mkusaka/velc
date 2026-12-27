//! hooks: stdio crates/velc-stdio/src/buffer.rs
use super::*;
use crate::pbt::*;

check!(stdio_copies, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let n = d.size(0, 300);
    let (from, to) = (d.place(0, n, 1), d.place(1, n, 1));
    d.remember();
    copy(from, to, n, tracked(), tracked());
    ensure!((0..n).all(|i| *to.add(i) == d.was(from.add(i))) && d.kept(to, n));
    d.remember();
    zero(to, n, tracked());
    ensure!((0..n).all(|i| *to.add(i) == 0) && d.kept(to, n));
    // Two parts of one array, which may overlap both ways.
    let size = n + d.size(0, 100);
    let all = d.place(0, size, 1);
    let (from, to) = (all.add(d.size(0, size - n)), all.add(d.size(0, size - n)));
    d.remember();
    copy_within(from, to, n, tracked(), tracked());
    ensure!((0..n).all(|i| *to.add(i) == d.was(from.add(i))) && d.kept(to, n));
    d.remember();
    valued(all, size);
    ensure!(d.kept(all, 0));
    let s = lent(all, size, tracked());
    ensure!(s.as_ptr() == all.cast_const() && s.len() == size);
});

check!(stdio_kernel, 5000, |d| {
    d.fill(0);
    d.fill(1);
    let size = d.size(0, 150);
    let from = d.place(0, size, 1);
    let text = slice::from_raw_parts(from, size);
    let (n, m) = (d.size(0, 100), d.size(0, 100));
    let both = d.place(1, n + m, 1);
    let second = d.place(2, m, 1);
    let fd = file(text);
    d.remember();
    let (r, _) = kernel_read(fd, both, n, tracked());
    ensure!(r == size.min(n) as isize && (0..r as usize).all(|i| *both.add(i) == text[i]) && d.kept(both, n));
    c::lseek(fd, 0, 0);
    let (r, _) = kernel_readv(fd, both, n, second, m, tracked(), tracked());
    ensure!(r == size.min(n + m) as isize);
    ensure!((0..r as usize).all(|i| if i < n { *both.add(i) } else { *second.add(i - n) } == text[i]));
    c::close(fd);
    // Out again, with or without the first part.
    let whole = d.bool() || n == 0;
    let fd = file(b"");
    let first = if whole { n } else { 0 };
    let r = kernel_writev(fd, whole, both, first, second, m, tracked(), tracked(), ghost());
    ensure!(r == (first + m) as isize && c::lseek(fd, 0, 0) == 0);
    let back = d.place(0, 200, 1);
    ensure!(c::read(fd, back, 200) == r);
    ensure!((0..r as usize).all(|i| *back.add(i) == if i < first { *both.add(i) } else { *second.add(i - first) }));
    c::close(fd);
    ensure!(kernel_read(fd, both, n, tracked()).0 == -1 && kernel_readv(fd, both, n, second, m, tracked(), tracked()).0 == -1);
    ensure!(kernel_writev(fd, true, both, n, second, m, tracked(), tracked(), ghost()) == -1);
});

unsafe extern "C" fn counted(data: *mut c_void, to: *mut u8, n: usize) -> isize {
    unsafe {
        let most = *data.cast::<usize>();
        to.write_bytes(9, n.min(most));
        if most == usize::MAX { -1 } else { n.min(most) as isize }
    }
}
check!(stdio_reader, 5000, |d| {
    let n = d.size(0, 100);
    let to = d.place(0, n, 1);
    let mut most = d.pick(&[0, 1, 50, 100, usize::MAX]);
    d.remember();
    ensure!(Reader { read: None, data: ptr::null_mut() }.call(to, n, tracked()) == -1 && d.kept(to, 0));
    let reader = Reader { read: Some(counted), data: (&raw mut most).cast() };
    ensure!(reader.call(to, n, tracked()) == if most == usize::MAX { -1 } else { n.min(most) as isize } && d.kept(to, n));
});
