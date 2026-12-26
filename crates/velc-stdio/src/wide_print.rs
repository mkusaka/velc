//! Wide-buffer front end for the existing checked integer and binary64 core.
//! wchar_t is signed i32 on the Linux x86_64 musl ABI.
#![allow(clippy::manual_range_contains)]
use super::super::format_grammar::{BIG_L, J, L, LL, T, Z};
use super::super::output_bounds::decimal_step;
use super::super::streams::wide_streams as ws;
use super::*;
#[path = "wide_positional.rs"]
mod wide_positional;
#[path = "wide_stream_printf.rs"]
mod wide_stream_printf;
use vstd::prelude::*;
use wide_positional::{Access, Kind};
const EILSEQ: i32 = 84;
#[repr(C)]
struct MbState([u32; 2]);
unsafe extern "C" {
    fn mbrtowc(out: *mut i32, src: *const u8, n: usize, state: *mut MbState) -> usize;
    fn wcrtomb(out: *mut u8, wc: i32, state: *mut MbState) -> usize;
    fn btowc(b: i32) -> u32;
    fn strerror(e: i32) -> *const u8;
}
verus! {
fn wide_byte(c:i32)->(r:u8)
    ensures r==if 0<=c<=127 {c as u8}else{255u8}
{if 0<=c&&c<=127{c as u8}else{255}}
fn wide_flag(c:u8)->(r:Option<u8>)
    ensures r==if c==45{Some(LEFT)}else if c==43{Some(PLUS)}else if c==32{Some(SPACE)}
      else if c==35{Some(ALT)}else if c==48{Some(ZERO)}else if c==39{Some(0u8)}else{None}
{match c{b'-'=>Some(LEFT),b'+'=>Some(PLUS),b' '=>Some(SPACE),b'#'=>Some(ALT),b'0'=>Some(ZERO),b'\''=>Some(0),_=>None}}
fn buffer_result(len:usize,cap:usize)->(r:bool)
    ensures r==(len<cap)
{len<cap}
fn rejected_pointer(physical:usize,debit:usize)->(r:Option<usize>)
    requires debit<=physical
    ensures r.is_some()==(debit<physical),
        r.is_some() ==> r.unwrap()==debit+1 && r.unwrap()<=physical
{if debit<physical{Some(debit+1)}else{None}}
fn adjusted_count(physical:usize,debit:usize)->(r:usize)
    requires debit<=physical
    ensures r+debit==physical
{physical-debit}
fn encoded_length(n:usize)->(r:bool)
    ensures r==(1<=n<=4)
{1<=n&&n<=4}
fn extended_form(len:u8,c:u8)->(r:bool)
    ensures r==(len==BIG_L && (c==97||c==65||c==101||c==69||c==102||c==70||c==103||c==71))
{len==BIG_L && matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')}
fn takes_wchar(len:u8,c:u8)->(r:bool)
    ensures r==((len==0&&(c==67||c==83))||(len==3&&(c==99||c==115)))
{(len==PLAIN&&(c==b'C'||c==b'S'))||(len==L&&(c==b'c'||c==b's'))}
}
struct Source(*const i32);
impl Source {
    fn peek(&self) -> i32 {
        unsafe { *self.0 }
    }
    fn advance(&mut self) -> i32 {
        let c = self.peek();
        if c != 0 {
            self.0 = unsafe { self.0.add(1) };
        }
        c
    }
    fn digit_run(&mut self) -> Result<usize, i32> {
        let mut n = 0;
        while let b @ b'0'..=b'9' = wide_byte(self.peek()) {
            n = decimal_step(n, b).ok_or(EOVERFLOW)?;
            self.advance();
        }
        Ok(n)
    }
    fn argument_index(&mut self) -> u8 {
        let c = wide_byte(self.peek());
        if c.is_ascii_digit() && unsafe { *self.0.add(1) } == i32::from(b'$') {
            self.advance();
            self.advance();
            // %0$ is not a real index; retain a sentinel for planner rejection.
            if c == b'0' { 255 } else { c - b'0' }
        } else {
            0
        }
    }
    fn field(&mut self) -> Result<Field, i32> {
        if self.peek() == i32::from(b'*') {
            self.advance();
            Ok(Field::Star(self.argument_index()))
        } else {
            self.digit_run().map(Field::Number)
        }
    }
    fn directive(&mut self) -> Result<Directive, i32> {
        let index = self.argument_index();
        let mut flags = 0;
        while let Some(f) = wide_flag(wide_byte(self.peek())) {
            flags |= f;
            self.advance();
        }
        let width = self.field()?;
        let prec = if self.peek() == i32::from(b'.') {
            self.advance();
            // The conversion decides whether a large precision is an error.
            Some(self.field().unwrap_or_else(|_| {
                while wide_byte(self.peek()).is_ascii_digit() {
                    self.advance();
                }
                Field::Overflow
            }))
        } else {
            None
        };
        let mut c = wide_byte(self.advance());
        let len = match c {
            b'h' | b'l' => {
                let next = wide_byte(self.advance());
                if next == c {
                    let l = if c == b'h' { HH } else { LL };
                    c = wide_byte(self.advance());
                    l
                } else {
                    let l = if c == b'h' { H } else { L };
                    c = next;
                    l
                }
            }
            b'j' | b'z' | b't' | b'L' => {
                let l = match c {
                    b'j' => J,
                    b'z' => Z,
                    b't' => T,
                    _ => BIG_L,
                };
                c = wide_byte(self.advance());
                l
            }
            _ => PLAIN,
        };
        Ok(Directive {
            flags,
            width,
            prec,
            len,
            conv: c,
            index,
        })
    }
    fn next_directive(&mut self) -> Result<Option<Directive>, i32> {
        loop {
            match self.advance() {
                0 => return Ok(None),
                37 if self.peek() == 37 => {
                    self.advance();
                }
                37 => return self.directive().map(Some),
                _ => {}
            }
        }
    }
}
#[derive(Clone, Copy)]
enum Field {
    Number(usize),
    Star(u8),
    Overflow,
}
impl Field {
    fn is_indexed(self) -> bool {
        matches!(self,Self::Star(p) if p!=0)
    }
}
struct Directive {
    flags: u8,
    width: Field,
    prec: Option<Field>,
    len: u8,
    conv: u8,
    index: u8,
}
impl Directive {
    fn arg_kind(&self) -> Result<Kind, i32> {
        Ok(match self.conv {
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' if self.len != BIG_L => {
                if matches!(self.len, PLAIN | H | HH) {
                    Kind::Int
                } else {
                    Kind::Word
                }
            }
            b'p' if self.len == PLAIN => Kind::Pointer,
            c if extended_form(self.len, c) => Kind::Extended,
            b'a' | b'A' | b'f' | b'F' | b'e' | b'E' | b'g' | b'G'
                if matches!(self.len, PLAIN | L) =>
            {
                Kind::Double
            }
            b'c' | b'C'
                if takes_wchar(self.len, self.conv) || (self.len == PLAIN && self.conv == b'c') =>
            {
                Kind::Int
            }
            b's' | b'S' if takes_wchar(self.len, self.conv) => Kind::Wide,
            b's' if self.len == PLAIN => Kind::Bytes,
            b'n' => match self.len {
                HH => Kind::Count8,
                H => Kind::Count16,
                PLAIN => Kind::Count32,
                L | LL | J | Z | T | BIG_L => Kind::Count64,
                _ => return Err(EINVAL),
            },
            b'm' if self.len == PLAIN => Kind::Empty,
            _ => return Err(EINVAL),
        })
    }
    fn resolve(self, args: &mut Access<'_>) -> Result<(Spec, u8), i32> {
        let mut flags = self.flags;
        let width = match self.width {
            Field::Number(n) => n,
            Field::Star(i) => {
                let (n, left) = star_width(args.int(i)?).ok_or(EOVERFLOW)?;
                if left {
                    flags |= LEFT;
                }
                n
            }
            Field::Overflow => return Err(EOVERFLOW),
        };
        let prec = match self.prec {
            Some(Field::Number(n)) => Some(n),
            Some(Field::Star(i)) => usize::try_from(args.int(i)?).ok(),
            Some(Field::Overflow) if !pos_printf::ignores_overflow(self.conv) => {
                return Err(EOVERFLOW);
            }
            _ => None,
        };
        Ok((
            Spec {
                flags,
                width,
                prec,
                len: self.len,
                conv: self.conv,
            },
            self.index,
        ))
    }
}
impl Out<'_> {
    fn wchar(&mut self, c: i32) -> Res {
        if let Target::Stream(f) = self.target {
            let (next, _) = append(self.len, 1, 0).ok_or(EOVERFLOW)?;
            if !f.failed() {
                ws::put(f, c);
            }
            self.len = next;
            return Ok(());
        }
        // Signed wchar_t is first validated by the active locale's native
        // encoder. C locale pseudo-code-units are preserved, not replaced.
        if !(0..128).contains(&c) {
            let mut scratch = [0_u8; 4];
            let mut state = MbState([0; 2]);
            let n = unsafe { wcrtomb(scratch.as_mut_ptr(), c, &mut state) };
            if !encoded_length(n) {
                return Err(EILSEQ);
            }
        }
        let Target::Wide(dst, cap) = self.target else {
            return Err(EINVAL);
        };
        let (next, write) = append(self.len, 1, cap).ok_or(EOVERFLOW)?;
        if write != 0 {
            unsafe { dst.add(self.len).write(c) };
        }
        self.len = next;
        Ok(())
    }
}
/// Numbers and padding go through the narrow formatter, whose output to an
/// unbuffered stream is collected. Characters are written one by one.
fn number(out: &mut Out<'_>, run: impl FnOnce(&mut Out<'_>) -> Res) -> Res {
    let Target::Stream(f) = out.target else {
        return run(out);
    };
    let mut r = Ok(());
    super::formatted(f, || {
        r = run(out);
        0
    });
    r
}
fn blanks(out: &mut Out<'_>, n: usize) -> Res {
    if n == 0 || out.failed() {
        return Ok(());
    }
    number(out, |out| out.repeat(b' ', n))
}
unsafe fn narrow_char(s: *const u8) -> Result<Option<(i32, usize)>, i32> {
    let first = unsafe { s.read() };
    if first == 0 {
        return Ok(None);
    }
    if first < 128 {
        return Ok(Some((i32::from(first), 1)));
    }
    // Feed exactly the next byte on each restartable conversion. A precision-
    // limited caller need not supply bytes beyond the completed wide character.
    let mut wc = 0;
    let mut state = MbState([0; 2]);
    // C narrow arguments are decoded in the calling thread's locale.
    // The already oriented FILE separately owns the output encoding.
    for i in 0..4 {
        let k = unsafe { mbrtowc(&mut wc, s.add(i), 1, &mut state) };
        if k == 1 {
            return Ok(Some((wc, i + 1)));
        }
        if k != usize::MAX - 1 {
            return Err(EILSEQ);
        }
    }
    Err(EILSEQ)
}
unsafe fn narrow_string(out: &mut Out<'_>, sp: &Spec, s: *const u8) -> Res {
    let s = if s.is_null() {
        c"(null)".as_ptr().cast::<u8>()
    } else {
        s
    };
    let lim = sp.prec.unwrap_or(i32::MAX as usize);
    let (mut p, mut chars) = (s, 0);
    while chars < lim {
        let Some((_, k)) = (unsafe { narrow_char(p) })? else {
            break;
        };
        p = unsafe { p.add(k) };
        chars += 1;
    }
    if sp.prec.is_none() && chars == lim && unsafe { p.read() } != 0 {
        return Err(EOVERFLOW);
    }
    let pad = width_padding(sp.width, chars);
    if sp.flags & LEFT == 0 {
        blanks(out, pad)?;
    }
    p = s;
    for _ in 0..chars {
        let (wc, k) = unsafe { narrow_char(p) }?.ok_or(EILSEQ)?;
        out.wchar(wc)?;
        p = unsafe { p.add(k) };
    }
    if sp.flags & LEFT != 0 {
        blanks(out, pad)?;
    }
    Ok(())
}
unsafe fn wide_string(out: &mut Out<'_>, sp: &Spec, s: *const i32) -> Res {
    let lim = sp.prec.unwrap_or(i32::MAX as usize);
    let mut n = 0;
    while n < lim && unsafe { s.add(n).read() } != 0 {
        n += 1;
    }
    if sp.prec.is_none() && n == lim && unsafe { s.add(n).read() } != 0 {
        return Err(EOVERFLOW);
    }
    let pad = width_padding(sp.width, n);
    if sp.flags & LEFT == 0 {
        blanks(out, pad)?;
    }
    for j in 0..n {
        out.wchar(unsafe { s.add(j).read() })?;
    }
    if sp.flags & LEFT != 0 {
        blanks(out, pad)?;
    }
    Ok(())
}
unsafe fn store_count(count: usize, len: u8, p: *mut u8) -> Res {
    match len {
        HH => unsafe { p.write(count as u8) },
        H => unsafe { p.cast::<u16>().write(count as u16) },
        PLAIN => unsafe { p.cast::<i32>().write(count as i32) },
        L | LL | J | Z | T => unsafe { p.cast::<i64>().write(count as i64) },
        // The reference takes the pointer and stores nothing.
        BIG_L => {}
        _ => return Err(EINVAL),
    }
    Ok(())
}
fn wide_format(out: &mut Out<'_>, fmt: *const i32, args: &mut VaList) -> Result<usize, i32> {
    let mut src = Source(fmt);
    let mut args = Access::new(fmt, args)?;
    let mut debit = 0;
    loop {
        let c = src.advance();
        if c == 0 {
            return Ok(adjusted_count(out.len, debit));
        }
        if c != i32::from(b'%') {
            out.wchar(c)?;
            continue;
        }
        if src.peek() == i32::from(b'%') {
            src.advance();
            out.wchar(i32::from(b'%'))?;
            continue;
        }
        let parsed = src.directive()?;
        let kind = parsed.arg_kind()?;
        if kind == Kind::Empty && parsed.index != 0 {
            return Err(EINVAL);
        }
        let (sp, index) = parsed.resolve(&mut args)?;
        out.check()?;
        match sp.conv {
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' => {
                let signed = matches!(sp.conv, b'd' | b'i');
                let raw = match sp.len {
                    PLAIN | HH | H => args.int(index)? as u32 as u64,
                    _ => args.word(index)?,
                };
                number(out, |out| sp.integer(out, narrow(sp.len, raw, signed)))?;
            }
            b'p' if sp.len == PLAIN => {
                // The pinned musl wide engine consumes a genuine void*, then
                // its generated narrow modifier rejects the directive. A -1
                // result is debited from the logical count, not from memory.
                // A negative intermediate count is not propagated: a later
                // signed INT_MAX subtraction in the reference is undefined.
                let _ = args.pointer(index)?;
                super::super::streams::errno(EINVAL);
                debit = rejected_pointer(out.len, debit).ok_or(EINVAL)?;
            }
            c if extended_form(sp.len, c) => {
                // SysV overflow storage is read as the 64-bit significand
                // plus signed exponent, never promoted through binary64.
                let (sig, se) = args.long_double_bits(index)?;
                number(out, |out| sp.floating80(out, sig, se))?;
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A'
                if matches!(sp.len, PLAIN | L) =>
            {
                let bits = args.double_bits(index)?;
                number(out, |out| sp.floating(out, bits, true))?;
            }
            b'c' | b'C' if takes_wchar(sp.len, sp.conv) || (sp.len == PLAIN && sp.conv == b'c') => {
                let raw = args.int(index)?;
                let wc = if takes_wchar(sp.len, sp.conv) {
                    raw
                } else {
                    (unsafe { btowc(raw) }) as i32
                };
                let pad = width_padding(sp.width, 1);
                if sp.flags & LEFT == 0 {
                    blanks(out, pad)?;
                }
                out.wchar(wc)?;
                if sp.flags & LEFT != 0 {
                    blanks(out, pad)?;
                }
            }
            b's' | b'S' if takes_wchar(sp.len, sp.conv) || (sp.len == PLAIN && sp.conv == b's') => {
                let p = args.pointer(index)?;
                if takes_wchar(sp.len, sp.conv) {
                    unsafe { wide_string(out, &sp, p.cast()) }?;
                } else {
                    unsafe { narrow_string(out, &sp, p) }?;
                }
            }
            b'm' if sp.len == PLAIN => {
                unsafe { narrow_string(out, &sp, strerror(*__errno_location())) }?;
            }
            b'n' => unsafe {
                store_count(
                    adjusted_count(out.len, debit),
                    sp.len,
                    args.pointer(index)?.cast_mut(),
                )
            }?,
            _ => return Err(EINVAL),
        }
    }
}
/// # Safety
/// Valid wchar_t destination (unless cap==0), format and SysV variadic storage
/// with destination objects and input arrays matching all conversion contracts.
#[unsafe(no_mangle)]
unsafe extern "C" fn vswprintf(
    dst: *mut i32,
    cap: usize,
    fmt: *const i32,
    args: *const VaList,
) -> i32 {
    if cap == 0 {
        return -1;
    }
    let mut out = Out {
        target: Target::Wide(dst, cap),
        len: 0,
    };
    let result = wide_format(&mut out, fmt, &mut unsafe { args.read() });
    out.terminate();
    match result {
        Ok(count) if buffer_result(count, cap) => count as i32,
        Ok(_) => -1,
        Err(e) => fail(e, -1),
    }
}
