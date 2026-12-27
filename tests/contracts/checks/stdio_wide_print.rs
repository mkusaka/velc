//! hooks: stdio crates/velc-stdio/src/wide_print.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::{locale, *};

check!(wide_encodable, 20000, |d| {
    let utf = d.bool();
    locale(utf);
    let c = some_char(d);
    ensure!(encodable(c) == encoded(c, utf).is_some());
    let b = d.size(0, 256) as i32 - 1;
    let same = if (0..128).contains(&b) { b } else if utf || b < 0 { -1 } else { 0xdf00 + b };
    ensure!(widened(b) == same);
});

check!(wide_decode, 20000, |d| {
    let utf = d.bool();
    locale(utf);
    let c = some_char(d);
    given!(c != 0);
    let Some((bytes, n)) = encoded(c, utf) else { return Outcome::Skipped };
    ensure!(single(bytes[0], tracked()) == (0..128).contains(&c));
    let mut state = [0; 2];
    let mut wc = 0;
    for (i, b) in bytes[..n].iter().enumerate() {
        ensure!(decode(*b, &mut wc, &mut state, tracked()) == if i + 1 == n { 1 } else { usize::MAX - 1 });
    }
    ensure!(wc == c && state == [0; 2]);
    // A byte that starts nothing.
    let bad = d.pick(&[0x80u8, 0xbf, 0xc0, 0xc1, 0xf5, 0xff]);
    ensure!(!single(bad, tracked()));
    let r = decode(bad, &mut wc, &mut state, tracked());
    ensure!(if utf { r == usize::MAX && errno_now() == 84 } else { r == 1 && wc == 0xdf00 + i32::from(bad) });
});

static mut WRITTEN: ([u8; 1000], usize, u32) = ([0; 1000], 0, 0);
unsafe extern "C" fn keep(_: *mut c_void, from: *const u8, n: usize) -> isize {
    unsafe {
        let w = &mut *(&raw mut WRITTEN);
        w.0[w.1..w.1 + n].copy_from_slice(core::slice::from_raw_parts(from, n));
        w.1 += n;
        // Like musl, the end of a piece may be a write of nothing.
        w.2 += u32::from(n > 0);
        n as isize
    }
}
check!(wide_collected, 5000, |d| {
    let io = Functions { read: None, write: Some(keep), seek: None, close: None };
    let p = fopencookie(core::ptr::null_mut(), c"w".as_ptr().cast(), io);
    ensure!(!p.is_null());
    let buffered = d.bool();
    unsafe extern "C" {
        fn setvbuf(f: *mut c_void, at: *mut u8, mode: i32, n: usize) -> i32;
        fn fflush(f: *mut c_void) -> i32;
    }
    setvbuf(p, core::ptr::null_mut(), if buffered { 0 } else { 2 }, 0);
    WRITTEN = ([0; 1000], 0, 0);
    let sp = Spec {
        flags: d.raw() as u8 & 1,
        width: d.size(0, 200),
        prec: None,
        len: PLAIN,
        conv: d.pick(b"duxXo"),
    };
    let one = match d.raw() % 3 {
        0 => Piece::Blanks(d.size(0, 200)),
        1 => Piece::Integer(d.number()),
        _ => Piece::Double(f64::to_bits(d.size(0, 1 << 50) as f64)),
    };
    let sp = if matches!(one, Piece::Double(_)) { Spec { conv: b'f', prec: Some(0), ..sp } } else { sp };
    let mut out = Out::new(Target::Stream(Stream::new(&*p.cast())));
    ensure!(collected(&sp, &mut out, one) == Ok(()));
    // The same piece in an array, by functions that are proven but for the double.
    let mut room = [0xaa_u8; 400];
    let mut other = Out::new(Target::Buffer(Array::new(room.as_mut_ptr(), 400)));
    ensure!(piece(&sp, &mut other, one) == Ok(()) && other.len() == out.len());
    let n = out.len();
    let writes = WRITTEN.2;
    fflush(p);
    let w = &*(&raw const WRITTEN);
    ensure!(w.1 == n && w.0[..n] == room[..n]);
    ensure!(if buffered { writes == 0 } else { n > 80 || writes == u32::from(n > 0) });
    fclose(p);
    // An array is not for this function.
    ensure!(collected(&sp, &mut other, one) == Ok(()) && other.len() == n);
});

check!(wide_constants, 100, |d| {
    put_errno(d.number() as i32);
    no_pointer();
    ensure!(errno_now() == 22);
    ensure!(core::ffi::CStr::from_ptr(null_text().cast()) == c"(null)");
});
