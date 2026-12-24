//! Floating input items. The item is read byte by byte and rewritten as
//! digits and a scale in a buffer of fixed size; velc-strtod converts that.
use super::item::{Item, Source};
use super::{Fail, FloatValue, Size, decode, errno};
use core::mem::MaybeUninit;
use vstd::prelude::*;

const EINVAL: i32 = 22;
unsafe extern "C" {
    fn __velc_scan_float80(s: *const u8, len: usize, out: *mut FloatValue) -> usize;
    fn __velc_scan_float(
        s: *const u8,
        len: usize,
        double: bool,
        narrow: bool,
        out: *mut u64,
    ) -> usize;
}
/// More significant digits than any number halfway between two values has: 768
/// for binary64 and 11564 for binary128. One digit stands for all others.
const DIGITS: usize = 800;
const LONG_DIGITS: usize = 11600;
/// Sign, radix prefix, the digit for the rest, and the scale.
const EXTRA: usize = 16;

verus! {
const SCALE_LIMIT:i32=1000000;
/// Next length if a significant digit still fits.
#[inline(always)]
fn keep_digit(used:usize,cap:usize)->(r:Option<usize>)
    ensures r.is_some()==(used<cap),r.is_some() ==> r.unwrap()==used+1<=cap
{if used<cap{Some(used+1)}else{None}}
/// Append a digit to an exponent. Beyond 10^17 the digits do not matter.
#[inline(always)]
fn exponent_step(old:i64,d:u8)->(r:i64)
    requires 0<=old<=1000000000000000009,d<10
    ensures 0<=r<=1000000000000000009,
        old<=100000000000000000 ==> r==old*10+d,
        old>100000000000000000 ==> r==old
{if old<=100000000000000000{old*10+d as i64}else{old}}
/// Exponent for `kept` digits as an integer when the radix point stood after
/// `point` digits. Values outside of the limit overflow or underflow anyway.
fn scale(point:i64,exponent:i64,kept:usize,hex:bool)->(r:i32)
    ensures -SCALE_LIMIT<=r<=SCALE_LIMIT, ({
        let e=exponent+(point-kept)*if hex{4int}else{1int};
        r==if e>SCALE_LIMIT{SCALE_LIMIT as int}else if e< -SCALE_LIMIT{-SCALE_LIMIT as int}else{e}
    })
{
    let unit:i128=if hex{4}else{1};
    let shift=point as i128-kept as i128;
    assert(-0x2_0000_0000_0000_0000<shift<0x2_0000_0000_0000_0000);
    assert(-0x8_0000_0000_0000_0000<=shift*unit<=0x8_0000_0000_0000_0000) by(nonlinear_arith)
        requires -0x2_0000_0000_0000_0000<shift<0x2_0000_0000_0000_0000,unit==4||unit==1;
    let e=exponent as i128+shift*unit;
    if e>SCALE_LIMIT as i128{SCALE_LIMIT}
    else if e< -(SCALE_LIMIT as i128){-SCALE_LIMIT}
    else{e as i32}
}
fn scale_text(e:i32)->(r:(u8,[u8;7]))
    requires -SCALE_LIMIT<=e<=SCALE_LIMIT
    ensures r.0==if e<0{45u8}else{43u8},
        forall|i:int| 0<=i<7 ==> 48<=#[trigger] r.1@[i]<=57,
        (if e<0{-e}else{e as int})==(r.1@[0]-48)*1000000+(r.1@[1]-48)*100000+(r.1@[2]-48)*10000
            +(r.1@[3]-48)*1000+(r.1@[4]-48)*100+(r.1@[5]-48)*10+(r.1@[6]-48)
{
    let v=(if e<0{-e}else{e}) as u32;
    let a=v/10;let b=a/10;let c=b/10;let d=c/10;let f=d/10;let g=f/10;
    (if e<0{45}else{43},[48+g as u8,48+(f%10) as u8,48+(d%10) as u8,48+(c%10) as u8,
        48+(b%10) as u8,48+(a%10) as u8,48+(v%10) as u8])
}
}

/// The rewritten item. Every write stays below the digit limit plus EXTRA.
struct Token {
    p: *mut u8,
    len: usize,
}
impl Token {
    #[inline(always)]
    fn push(&mut self, b: u8) {
        unsafe { self.p.add(self.len).write(b) };
        self.len += 1;
    }
    fn text(&mut self, s: &[u8]) {
        for &b in s {
            self.push(b);
        }
    }
}

/// Take letters while they spell `word`, whatever their case. Returns their
/// number. `b` is the next byte, or the last one after the whole word.
fn spell<S: Source>(c: &mut Item<S>, b: &mut i32, word: &[u8]) -> usize {
    let mut n = 0;
    for &want in word {
        if *b | 32 != i32::from(want) {
            break;
        }
        n += 1;
        if n < word.len() {
            *b = c.get();
        }
    }
    n
}
#[inline(always)]
fn digit(b: i32, base: u64) -> Option<u8> {
    (b >= 0 && decode(b as u8) < base).then_some(b as u8)
}
fn exponent<S: Source>(c: &mut Item<S>) -> Result<i64, Fail> {
    let mut b = c.get();
    let negative = b == i32::from(b'-');
    if negative || b == i32::from(b'+') {
        b = c.get();
    }
    if digit(b, 10).is_none() {
        c.unget();
        return Err(Fail::Match);
    }
    let mut e = 0;
    while let Some(d) = digit(b, 10) {
        e = exponent_step(e, d - b'0');
        b = c.get();
    }
    c.unget();
    Ok(if negative { -e } else { e })
}
/// Rewrite the open item with at most `limit` digits. As for an integer, there
/// may be blanks in front.
fn lex<S: Source>(c: &mut Item<S>, limit: usize, out: &mut Token) -> Result<(), Fail> {
    let refuse = |c: &mut Item<S>| {
        c.unget();
        errno(EINVAL);
        Err(Fail::Match)
    };
    let mut b = c.solid();
    if b == i32::from(b'-') || b == i32::from(b'+') {
        if b == i32::from(b'-') {
            out.push(b'-');
        }
        b = c.get();
    }
    match spell(c, &mut b, b"infinity") {
        0 => {}
        n @ (3 | 8) => {
            if n == 3 {
                c.unget();
            }
            out.text(b"inf");
            return Ok(());
        }
        _ => return refuse(c),
    }
    match spell(c, &mut b, b"nan") {
        0 => {}
        3 => {
            if c.get() != i32::from(b'(') {
                c.unget();
            } else {
                loop {
                    b = c.get();
                    if b == i32::from(b')') {
                        break;
                    }
                    if digit(b, 36).is_none() && b != i32::from(b'_') {
                        return refuse(c);
                    }
                }
            }
            out.text(b"nan");
            return Ok(());
        }
        _ => return refuse(c),
    }
    let mut hex = false;
    let mut seen = false;
    if b == i32::from(b'0') {
        b = c.get();
        hex = b | 32 == i32::from(b'x');
        if hex {
            b = c.get();
            out.text(b"0x");
        } else {
            seen = true;
        }
    }
    // Zeros in front of the number move the radix point only.
    let zeros = |c: &mut Item<S>, b: &mut i32, seen: &mut bool| {
        let mut n = 0;
        while *b == i32::from(b'0') {
            *seen = true;
            n += 1;
            *b = c.get();
        }
        n
    };
    zeros(c, &mut b, &mut seen);
    let mut dot = b == i32::from(b'.');
    let mut point = 0i64;
    if dot {
        b = c.get();
        point -= zeros(c, &mut b, &mut seen);
    }
    let (mut count, mut kept, mut more) = (0i64, 0, false);
    loop {
        if let Some(d) = digit(b, if hex { 16 } else { 10 }) {
            seen = true;
            count += 1;
            if let Some(n) = keep_digit(kept, limit) {
                kept = n;
                out.push(d);
            } else {
                more |= d != b'0';
            }
        } else if b == i32::from(b'.') && !dot {
            dot = true;
            point = count;
        } else {
            break;
        }
        b = c.get();
    }
    if !dot {
        point = count;
    }
    if !seen {
        if !hex {
            return refuse(c);
        }
        c.unget();
        return Err(Fail::Match);
    }
    let mark = if hex { b'p' } else { b'e' };
    let e = if b | 32 == i32::from(mark) {
        exponent(c)?
    } else {
        c.unget();
        0
    };
    if kept == 0 {
        out.push(b'0');
        return Ok(());
    }
    if more {
        out.push(b'1');
        kept += 1;
    }
    let scale = scale(point, e, kept, hex);
    if scale != 0 {
        let (sign, digits) = scale_text(scale);
        out.push(mark);
        out.push(sign);
        for b in digits.into_iter().skip_while(|&b| b == b'0') {
            out.push(b);
        }
    }
    Ok(())
}
/// Not inlined, so that other items do not need the stack of the digits.
#[inline(never)]
fn convert<S: Source, const N: usize>(
    c: &mut Item<S>,
    size: Size,
    assigned: bool,
) -> Result<FloatValue, Fail> {
    let mut text = MaybeUninit::<[u8; N]>::uninit();
    let mut token = Token {
        p: text.as_mut_ptr().cast(),
        len: 0,
    };
    lex(c, N - EXTRA, &mut token)?;
    let mut value = FloatValue { mant: 0, se: 0 };
    // SAFETY: the token is initialized and valid.
    unsafe {
        if size == Size::Extended {
            __velc_scan_float80(token.p, token.len, &mut value);
        } else {
            __velc_scan_float(
                token.p,
                token.len,
                size == Size::Long,
                assigned,
                &mut value.mant,
            );
        }
    }
    Ok(value)
}
/// Read the open item. Integer sizes have no floating type.
pub(super) fn value<S: Source>(
    c: &mut Item<S>,
    size: Size,
    assigned: bool,
) -> Result<FloatValue, Fail> {
    match size {
        Size::Int | Size::Long => convert::<S, { DIGITS + EXTRA }>(c, size, assigned),
        Size::Extended => convert::<S, { LONG_DIGITS + EXTRA }>(c, size, assigned),
        _ => Err(Fail::Match),
    }
}
