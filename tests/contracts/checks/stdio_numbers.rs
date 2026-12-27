//! hooks: stdio crates/velc-stdio/src/stdio.rs
use super::*;
use crate::pbt::*;

/// Significand and exponent of n / 8.
fn extended(n: u64, negative: bool) -> (Significand, u16) {
    let sign = u16::from(negative) << 15;
    if n == 0 {
        return (0, sign);
    }
    let top = n.ilog2();
    let bits = if cfg!(target_arch = "aarch64") { 112 } else { 63 };
    (Significand::from(n) << (bits - top), (16383 + top - 3) as u16 | sign)
}

check!(printed_float, 20000, |d| {
    // Eighths have three decimals, so the text is known without arithmetic on floating numbers.
    let long = d.bool();
    let n = if long { d.number() } else { d.number() & ((1 << 53) - 1) };
    let negative = d.bool();
    let special = d.raw() % 8;
    let conv = d.pick(b"fF");
    let sp = Spec { flags: d.raw() as u8 & (LEFT | PLUS | ZERO), width: d.size(0, 60), prec: Some(3), len: PLAIN, conv };
    let (mut body, mut k) = ([0; 40], 40);
    if special == 1 || special == 2 {
        k = 37;
        body[k..].copy_from_slice(match (special == 1, conv == b'f') {
            (true, true) => b"inf",
            (true, false) => b"INF",
            (false, true) => b"nan",
            (false, false) => b"NAN",
        });
    } else {
        let (mut whole, mut part) = (n / 8, n % 8 * 125);
        for _ in 0..3 {
            k -= 1;
            body[k] = b'0' + (part % 10) as u8;
            part /= 10;
        }
        k -= 1;
        body[k] = b'.';
        while body[k] == b'.' || whole != 0 {
            k -= 1;
            body[k] = b'0' + (whole % 10) as u8;
            whole /= 10;
        }
    }
    let body = &body[k..];
    let sign: &[u8] = if negative { b"-" } else if sp.flags & PLUS != 0 { b"+" } else { b"" };
    let pad = sp.width.saturating_sub(body.len() + sign.len());
    let zeros = sp.flags & (LEFT | ZERO) == ZERO && body.len() > 3;
    let (mut want, mut len) = ([0; 100], 0);
    let mut add = |text: &[u8]| {
        want[len..len + text.len()].copy_from_slice(text);
        len += text.len();
    };
    let (spaces, noughts) = ([b' '; 60], [b'0'; 60]);
    if sp.flags & LEFT == 0 && !zeros {
        add(&spaces[..pad]);
    }
    add(sign);
    if zeros {
        add(&noughts[..pad]);
    }
    add(body);
    if sp.flags & LEFT != 0 {
        add(&spaces[..pad]);
    }
    // The array may be too small, or there may be none.
    let cap = d.size(0, 100);
    d.fill(0);
    let at = d.place(0, cap, 1);
    d.remember();
    let mut out = Out::new(Target::Buffer(Array::new(at, cap)));
    let r = if long {
        let (sig, se) = match special {
            // Only x86-64 stores the integer bit, which these have there.
            1 | 2 => {
                let integer = if cfg!(target_arch = "x86_64") { 1 << 63 } else { 0 };
                let quiet = if special == 1 { 0 } else { 1 << (Significand::BITS.min(113) - 2) };
                (integer | quiet, 0x7fff | u16::from(negative) << 15)
            }
            _ => extended(n, negative),
        };
        // A finite number goes there directly or through the choice of the form.
        if special != 1 && special != 2 && d.bool() {
            long_decimal(&sp, &mut out, sig, se)
        } else {
            long_double(&sp, &mut out, sig, se)
        }
    } else {
        let bits = match special {
            1 => 0x7ff0_0000_0000_0000,
            2 => 0x7ff8_0000_0000_0000,
            _ => (n as f64 / 8.0).to_bits(),
        };
        let bits = bits | u64::from(negative) << 63;
        if special != 1 && special != 2 && d.bool() { decimal(&sp, &mut out, bits) } else { double(&sp, &mut out, bits) }
    };
    ensure!(r.is_ok() && out.len() == len);
    out.terminate();
    let there = len.min(cap.saturating_sub(1));
    ensure!((0..there).all(|i| *at.add(i) == want[i]) && (cap == 0 || *at.add(there) == 0));
    ensure!(d.kept(at, if cap == 0 { 0 } else { there + 1 }));
});
