//! hooks: stdio crates/velc-stdio/src/wide_streams.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::{encoded, fclose, locale, reader, some_char, some_text};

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
    // The end of the file in a character.
    let p = reader(b"\xc3", d.pick(&[0, 2]));
    let f = &mut Stream::new(&*p.cast());
    put_errno(0);
    ensure!(next(f) == if utf { WEOF } else { 0xdfc3 } && f.file().failed() == utf);
    ensure!(errno_now() == if utf { EILSEQ } else { 0 });
    fclose(p);
});

check!(stream_state, 2000, |d| {
    let utf = d.bool();
    locale(utf);
    let p = reader(b"some text", d.pick(&[0, 2]));
    let f = &mut Stream::new(&*p.cast());
    ensure!(f.next() == (i32::from(b's'), false));
    let left = &b"ome text"[..f.buffer().peek().len()];
    orient(f);
    locale(!utf);
    orient(f);
    ensure!(is_utf(f) == utf && f.buffer().peek() == left);
    f.file().raise(F_EOF);
    ensure!(!f.file().failed());
    broken(f);
    ensure!(f.file().failed() && f.file().has(F_EOF) && f.buffer().peek() == left);
    continues(f);
    ensure!(f.file().failed() && !f.file().has(F_EOF) && f.buffer().peek() == left);
    fclose(p);
    put_errno(0);
    illegal();
    ensure!(errno_now() == EILSEQ);
    locale(utf);
});

check!(stream_decode, 20000, |d| {
    let utf = d.bool();
    let c = some_char(d);
    let Some((bytes, n)) = encoded(c, utf) else { return Outcome::Skipped };
    // At once, whatever follows it, and in two parts.
    let width = if c == 0 { 0 } else { n };
    ensure!(decode(&bytes, &mut 0, utf) == (width, c) && decode(&bytes[..n], &mut 0, utf) == (width, c));
    if n > 1 {
        let (k, mut state) = (d.size(1, n - 1), 0);
        ensure!(decode(&bytes[..k], &mut state, utf).0 == usize::MAX - 1);
        ensure!(decode(&bytes[k..n], &mut state, utf) == (n - k, c));
    }
    ensure!(decode(b"\xff", &mut 0, true).0 == usize::MAX);
});
