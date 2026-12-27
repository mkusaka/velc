//! hooks: stdio crates/velc-stdio/src/sink.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::*;

check!(sink_set_bytes, 20000, |d| {
    let (k, n) = (d.size(0, 100), d.size(0, 300));
    let b = d.byte();
    d.fill(0);
    let at = d.place(0, k + n, 1);
    d.remember();
    set_bytes(at, k, b, n, tracked());
    ensure!((0..n).all(|i| *at.add(k + i) == b) && d.kept(at.add(k), n));
});

check!(sink_over, 5000, |d| {
    let n = d.size(0, 100);
    d.fill(0);
    let at = d.place(0, 4 * n, 4);
    d.remember();
    let a = Array::over(core::slice::from_raw_parts_mut(at.cast::<i32>(), n));
    ensure!(a.at == at.cast() && a.cap() == n);
    let a = Array::over(core::slice::from_raw_parts_mut(at, 4 * n));
    ensure!(a.at == at && a.cap() == 4 * n && d.kept(at, 0));
});

check!(sink_stream, 2000, |d| {
    let e = d.number() as i32;
    put_errno(e);
    ensure!(last_error() == e);
    let utf = d.bool();
    locale(utf);
    d.fill(0);
    let mode = d.pick(&[0, 1, 2]);
    let (p, fd) = writer(mode);
    let f = &*p.cast::<File>();
    ensure!(!broken(f) && !started(f));
    let (mut want, mut n) = ([0; 1200], 0);
    for _ in 0..d.size(0, 6) {
        if d.bool() {
            let k = d.size(0, 150);
            let from = d.place(0, k, 1);
            let text = core::slice::from_raw_parts(from, k);
            send(f, text);
            want[n..n + k].copy_from_slice(text);
            n += k;
        } else {
            let c = some_char(d);
            send_wide(f, c);
            let Some((bytes, k)) = encoded(c, utf) else {
                ensure!(broken(f));
                break;
            };
            want[n..n + k].copy_from_slice(&bytes[..k]);
            n += k;
        }
        ensure!(!broken(f) && (n == 0 || mode == 2 || started(f)));
    }
    ensure!(wrote(p, fd, &want[..n]));
    let p = full();
    let f = &*p.cast::<File>();
    if d.bool() { send(f, b"x") } else { send_wide(f, 0x78) }
    ensure!(broken(f));
    fclose(p);
});
