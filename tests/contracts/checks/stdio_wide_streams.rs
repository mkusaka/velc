//! hooks: stdio crates/velc-stdio/src/wide_streams.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::{encoded, fclose, full, locale, reader, some_char, some_text, writer, wrote};

check!(stream_character, 20000, |d| {
    // The encoding is that of the stream, whatever the locale is now.
    locale(d.bool());
    let utf = d.bool();
    let c = some_char(d);
    d.fill(0);
    let to = d.place(0, 4, 1);
    d.remember();
    let r = encode(&mut *to.cast::<[u8; 4]>(), c, utf);
    ensure!(d.kept(to, 4));
    match encoded(c, utf) {
        Some((bytes, n)) => ensure!(r == n && (0..n).all(|i| *to.add(i) == bytes[i])),
        None => ensure!(r == usize::MAX),
    }
});

check!(stream_piece, 2000, |d| {
    d.fill(0);
    let (p, fd) = writer(d.pick(&[0, 1, 2]));
    let f = &mut Stream::new(&*p.cast());
    let (n, m) = (d.size(0, 1024), d.size(0, 200));
    let text = core::slice::from_raw_parts(d.place(0, n + m, 1), n + m);
    ensure!(write_piece(f, &text[..n]) && write_piece(f, &text[n..]));
    ensure!(wrote(p, fd, text));
    let p = full();
    ensure!(!write_piece(&mut Stream::new(&*p.cast()), b"x"));
    fclose(p);
});

check!(stream_next, 2000, |d| {
    let utf = d.bool();
    locale(utf);
    let (wide, n, all, len) = some_text(d, utf);
    let p = reader(&all[..len], d.pick(&[0, 2]));
    let f = &mut Stream::new(&*p.cast());
    ensure!(!is_utf(f));
    for c in &wide[..n] {
        ensure!(next(f) == *c as u32 && is_utf(f) == utf);
        // The first use fixes the encoding.
        locale(!utf);
    }
    ensure!(next(f) == WEOF && next(f) == WEOF && !f.file().failed());
    fclose(p);
    locale(utf);
    // What is no character: as in musl, only one that began well is an error of the stream,
    // and the byte that ends it stays.
    let p = reader(b"\xff\xc3x", 0);
    let f = &mut Stream::new(&*p.cast());
    ensure!(next(f) == if utf { WEOF } else { 0xdfff } && !f.file().failed());
    ensure!(next(f) == if utf { WEOF } else { 0xdfc3 } && f.file().failed() == utf && next(f) == 0x78);
    fclose(p);
});
