#![allow(clippy::missing_safety_doc)]
use super::format_grammar::{
    ALT, CHARACTER, H, HH, INTEGER, LEFT, PLAIN, PLUS, POINTER, SPACE, STRING, ZERO, conversion,
    scan_flags, scan_length, scan_literal,
};
use super::fragments;
use super::output_bounds::{cstr_len, decimal_scan, render_digits};
use super::streams::{__errno_location, File, OUTPUT, fail, formatted, locked, output};
#[cfg(target_arch = "x86_64")]
use super::vararg_verified::gp_slot;
use super::vararg_verified::narrow;
use core::{ffi::c_void, ptr};
use vstd::prelude::Ghost;
#[path = "narrow_wide.rs"]
mod narrow_wide;
#[path = "pos_printf.rs"]
mod pos_printf;
#[path = "wide_print.rs"]
mod wide_print;
#[path = "wide_scan.rs"]
mod wide_scan;
const EINVAL: i32 = 22;
const EOVERFLOW: i32 = 75;
use super::output_bounds::{
    append, effective_precision, int_padding, nul_at, signed_magnitude, star_width, width_padding,
};
unsafe fn str_len(s: *const u8, max: usize) -> usize {
    // C contract: either max readable bytes or a NUL before their end.
    // The raw caller-view association is trusted, scanning bounds are proved.
    unsafe { cstr_len(s, max, Ghost::assume_new()) }
}
type Res = Result<(), i32>;
pub(super) enum Target<'a> {
    Buffer(*mut u8, usize),
    Wide(*mut i32, usize),
    Stream(&'a File),
}
pub(super) struct Out<'a> {
    target: Target<'a>,
    len: usize,
}
impl Out<'_> {
    #[inline(always)]
    fn part(&mut self, p: *const u8, n: usize) -> Res {
        // An empty piece can only start the writing of a stream.
        if n == 0 && !matches!(self.target, Target::Stream(f) if !f.writes()) {
            return Ok(());
        }
        self.piece(p, n)
    }
    #[inline(always)]
    fn piece(&mut self, p: *const u8, n: usize) -> Res {
        let cap = match self.target {
            Target::Buffer(_, cap) | Target::Wide(_, cap) => cap,
            _ => 0,
        };
        let (next, copy) = append(self.len, n, cap).ok_or(EOVERFLOW)?;
        match self.target {
            Target::Buffer(dst, _) => {
                if copy != 0 {
                    unsafe { ptr::copy_nonoverlapping(p, dst.add(self.len), copy) }
                }
            }
            Target::Wide(dst, _) => {
                // Numeric renderers only pass ASCII bytes. Source windows and
                // destination capacity are established before this widening.
                for i in 0..copy {
                    unsafe { dst.add(self.len + i).write(i32::from(p.add(i).read())) }
                }
            }
            Target::Stream(f) => {
                // Later output is dropped once a write failed.
                if !f.failed() {
                    output(f, p, n);
                }
            }
        }
        self.len = next;
        Ok(())
    }
    pub(super) fn bytes(&mut self, s: &[u8]) -> Res {
        self.part(s.as_ptr(), s.len())
    }
    #[inline(always)]
    pub(super) fn repeat(&mut self, b: u8, n: usize) -> Res {
        if n == 0 { Ok(()) } else { self.fill(b, n) }
    }
    fn fill(&mut self, b: u8, n: usize) -> Res {
        let cap = match self.target {
            Target::Buffer(_, cap) | Target::Wide(_, cap) => cap,
            _ => 0,
        };
        let (next, fill) = append(self.len, n, cap).ok_or(EOVERFLOW)?;
        if let Target::Buffer(dst, _) = self.target {
            if fill != 0 {
                unsafe { ptr::write_bytes(dst.add(self.len), b, fill) }
            }
            self.len = next;
            return Ok(());
        }
        if let Target::Wide(dst, _) = self.target {
            for i in 0..fill {
                unsafe { dst.add(self.len + i).write(i32::from(b)) };
            }
            self.len = next;
            return Ok(());
        }
        let chunk = [b; 256];
        let mut remaining = n;
        while remaining != 0 {
            let k = remaining.min(chunk.len());
            self.bytes(&chunk[..k])?;
            remaining -= k;
        }
        Ok(())
    }
    /// Where a piece ends matters only to a stream.
    pub(super) fn is_stream(&self) -> bool {
        matches!(self.target, Target::Stream(_))
    }
    /// A conversion whose length does not fit writes nothing.
    fn admits(&self, n: usize) -> Res {
        append(self.len, n, 0).ok_or(EOVERFLOW).map(|_| ())
    }
    fn failed(&self) -> bool {
        matches!(self.target, Target::Stream(f) if f.failed())
    }
    /// No directive starts after an output error.
    fn check(&self) -> Res {
        if self.failed() {
            return Err(unsafe { *__errno_location() });
        }
        Ok(())
    }
    fn terminate(&mut self) {
        match self.target {
            Target::Buffer(p, n) => {
                if let Some(i) = nul_at(self.len, n) {
                    unsafe { p.add(i).write(0) }
                }
            }
            Target::Wide(p, n) => {
                if let Some(i) = nul_at(self.len, n) {
                    unsafe { p.add(i).write(0) }
                }
            }
            Target::Stream(_) => {}
        }
    }
}
struct Input(*const u8);
impl Input {
    fn peek(&self) -> u8 {
        unsafe { *self.0 }
    }
    fn pop(&mut self) -> u8 {
        let b = self.peek();
        if b != 0 {
            self.0 = unsafe { self.0.add(1) }
        }
        b
    }
    fn number(&mut self) -> Result<usize, i32> {
        // A well-formed C format points to a readable NUL-terminated string.
        let (n, value) = unsafe { decimal_scan(self.0, Ghost::assume_new()) }.ok_or(EOVERFLOW)?;
        self.0 = unsafe { self.0.add(n) };
        Ok(value)
    }
    fn digits(&mut self) {
        while self.peek().is_ascii_digit() {
            self.pop();
        }
    }
}
/// Significand of long double with its explicit integer bit: 64 bits for the
/// x86_64 binary80 format and 113 bits for the AArch64 binary128 format.
#[cfg(target_arch = "x86_64")]
pub(super) type Significand = u64;
#[cfg(target_arch = "aarch64")]
pub(super) type Significand = u128;
#[cfg(target_arch = "aarch64")]
use super::arch::VaList;
#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy)]
#[repr(C)]
struct VaList {
    gp_offset: u32,
    fp_offset: u32,
    overflow: *const u8,
    saved: *const u8,
}
#[cfg(target_arch = "x86_64")]
const _: () = {
    assert!(core::mem::size_of::<VaList>() == 24);
    assert!(core::mem::offset_of!(VaList, overflow) == 8);
    assert!(core::mem::offset_of!(VaList, saved) == 16);
};
#[cfg(target_arch = "x86_64")]
impl VaList {
    fn long_double_bits(&mut self) -> (u64, u16) {
        // SysV AMD64: long double is stack-only, aligned to 16, occupying 16 bytes.
        // The upper six bytes are padding and not read.
        use super::float_fmt::stack_alignment80;
        let pad = stack_alignment80((self.overflow.addr() & 15) as u8);
        unsafe {
            let p = self.overflow.add(pad);
            self.overflow = p.add(16);
            (p.cast::<u64>().read(), p.add(8).cast::<u16>().read())
        }
    }
    fn slot(&mut self) -> Result<*const u8, i32> {
        let (use_stack, offset, next) = gp_slot(self.gp_offset).ok_or(EINVAL)?;
        // GP area width and offsets are checked; real mapped vararg storage
        // and C argument type/alignment remain the FFI call preconditions.
        let p = unsafe {
            if use_stack {
                let p = self.overflow;
                self.overflow = self.overflow.add(8);
                p
            } else {
                self.saved.add(offset)
            }
        };
        self.gp_offset = next;
        Ok(p)
    }
    fn double_bits(&mut self) -> Result<u64, i32> {
        let (offset, next, stack) = super::float_fmt::fp_slot(self.fp_offset).ok_or(EINVAL)?;
        self.fp_offset = next;
        let p = unsafe {
            if stack {
                let q = self.overflow;
                self.overflow = q.add(8);
                q
            } else {
                self.saved.add(offset)
            }
        };
        Ok(unsafe { p.cast::<u64>().read() })
    }
}
#[cfg(target_arch = "aarch64")]
impl VaList {
    fn long_double_bits(&mut self) -> (u128, u16) {
        // The C format promises a long double argument at this position.
        let bits = unsafe { self.quad().cast::<u128>().read_unaligned() };
        super::float128::unpack(bits)
    }
    fn slot(&mut self) -> Result<*const u8, i32> {
        // Real mapped vararg storage is the FFI call precondition.
        Ok(unsafe { self.general() })
    }
    fn double_bits(&mut self) -> Result<u64, i32> {
        Ok(unsafe { self.double().cast::<u64>().read() })
    }
}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("va_entry.S"));
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    include_str!("../../velc-arch/src/va_macro_aarch64.S"),
    include_str!("va_entry_aarch64.S")
);
#[cfg(target_arch = "x86_64")]
use super::float_fmt::render80_into as render_extended;
#[cfg(target_arch = "aarch64")]
use super::float128::render128_into as render_extended;
pub(super) struct Spec {
    pub(super) flags: u8,
    pub(super) width: usize,
    pub(super) prec: Option<usize>,
    len: u8,
    pub(super) conv: u8,
}
impl Spec {
    fn read(input: &mut Input, args: &mut VaList) -> Result<Self, i32> {
        let (used, mut flags) = unsafe { scan_flags(input.0, Ghost::assume_new()) };
        input.0 = unsafe { input.0.add(used) };
        let width = if input.peek() == b'*' {
            input.pop();
            let (w, left) = star_width(args.int()?).ok_or(EOVERFLOW)?;
            if left {
                flags |= LEFT;
            }
            w
        } else {
            input.number()?
        };
        let mut overflow = false;
        let prec = if input.peek() == b'.' {
            input.pop();
            if input.peek() == b'*' {
                input.pop();
                usize::try_from(args.int()?).ok()
            } else {
                let n = input.number().ok();
                overflow = n.is_none();
                n
            }
        } else {
            None
        };
        if overflow {
            input.digits();
        }
        let (used, len) = unsafe { scan_length(input.0, Ghost::assume_new()) };
        input.0 = unsafe { input.0.add(used) };
        if overflow && !pos_printf::ignores_overflow(input.peek()) {
            return Err(EOVERFLOW);
        }
        Ok(Self {
            flags,
            width,
            prec,
            len,
            conv: input.pop(),
        })
    }
    fn pad_word(&self, out: &mut Out<'_>, p: *const u8, n: usize) -> Res {
        let padding = width_padding(self.width, n);
        out.admits(padding.saturating_add(n))?;
        if self.flags & LEFT == 0 {
            out.repeat(b' ', padding)?
        }
        out.part(p, n)?;
        if self.flags & LEFT != 0 {
            out.repeat(b' ', padding)?
        }
        Ok(())
    }
    // The reference raises status flags for every caller, so the last argument
    // of the positional and wide callers makes no difference.
    fn floating(&self, out: &mut Out<'_>, bits: u64, _flags: bool) -> Res {
        if !matches!(self.conv, b'a' | b'A') && (bits >> 52) & 0x7ff != 0x7ff {
            return super::float80_decimal::decimal64(self, out, bits);
        }
        self.floating_buffered(out, bits)
    }
    // Keep the large byte representation out of every generic caller's frame.
    #[inline(never)]
    fn floating_buffered(&self, out: &mut Out<'_>, bits: u64) -> Res {
        let mut rep = super::float_fmt::Repr::empty();
        super::float_fmt::render_into(&mut rep, bits, self.conv, self.prec, self.flags & ALT != 0)
            .ok_or(EOVERFLOW)?;
        self.float_parts(out, &rep)
    }
    fn floating80(&self, out: &mut Out<'_>, sig: Significand, se: u16) -> Res {
        if !matches!(self.conv, b'a' | b'A') && (se & 0x7fff) != 0x7fff {
            return super::float80_decimal::decimal80(self, out, sig, se);
        }
        self.floating80_buffered(out, sig, se)
    }
    // Hex/special representation and exact-decimal scratch must never be
    // reserved in the same frame, including through compiler inlining.
    #[inline(never)]
    fn floating80_buffered(&self, out: &mut Out<'_>, sig: Significand, se: u16) -> Res {
        let mut rep = super::float_fmt::Repr::empty();
        render_extended(
            &mut rep,
            sig,
            se,
            self.conv,
            self.prec,
            self.flags & ALT != 0,
        )
        .ok_or(EOVERFLOW)?;
        self.float_parts(out, &rep)
    }
    fn float_parts(&self, out: &mut Out<'_>, rep: &super::float_fmt::Repr) -> Res {
        let sign = if rep.negative {
            b"-"
        } else if self.flags & PLUS != 0 {
            b"+"
        } else if self.flags & SPACE != 0 {
            b" "
        } else {
            b"".as_slice()
        };
        let content = rep.n + sign.len() + rep.zeros;
        if content > i32::MAX as usize {
            return Err(EOVERFLOW);
        }
        let pad = width_padding(self.width, content);
        let zeros = rep.ordinary && self.flags & (LEFT | ZERO) == ZERO;
        if !zeros && self.flags & LEFT == 0 {
            out.repeat(b' ', pad)?;
        }
        if rep.ordinary && matches!(self.conv, b'a' | b'A') {
            let (radix, rest) = rep.bytes().split_at_checked(2).ok_or(EOVERFLOW)?;
            let mut prefix = [0; 3];
            for (to, from) in prefix.iter_mut().zip(sign.iter().chain(radix)) {
                *to = *from;
            }
            out.bytes(prefix.get(..sign.len() + 2).ok_or(EOVERFLOW)?)?;
            if zeros {
                out.repeat(b'0', pad)?;
            }
            if out.is_stream() || rep.zeros != 0 {
                fragments::hexadecimal(out, rest, rep.zeros)?;
            } else {
                out.bytes(rest)?;
            }
        } else {
            out.bytes(sign)?;
            if zeros {
                out.repeat(b'0', pad)?;
            }
            if rep.ordinary && out.is_stream() {
                fragments::text(out, rep.bytes(), rep.top)?;
            } else {
                out.bytes(rep.bytes())?;
            }
        }
        if self.flags & LEFT != 0 {
            out.repeat(b' ', pad)?;
        }
        Ok(())
    }
    fn integer(&self, out: &mut Out<'_>, raw: u64) -> Res {
        let signed = matches!(self.conv, b'd' | b'i');
        let ptr = self.conv == b'p';
        let base = match self.conv {
            b'o' => 8,
            b'x' | b'X' | b'p' => 16,
            _ => 10,
        };
        let upper = self.conv == b'X';
        let (raw, negative) = signed_magnitude(raw, signed);
        let mut prefix: &[u8] = b"";
        if signed {
            if negative {
                prefix = b"-";
            } else if self.flags & PLUS != 0 {
                prefix = b"+"
            } else if self.flags & SPACE != 0 {
                prefix = b" "
            }
        } else if raw != 0 && (self.flags & ALT != 0 || ptr) && base == 16 {
            prefix = if self.conv == b'X' { b"0X" } else { b"0x" }
        }
        let (digits, start) = render_digits(raw, base, upper, self.prec != Some(0) || ptr);
        let n = digits.len() - start;
        let precision = effective_precision(
            self.prec.unwrap_or(0),
            self.prec.is_some(),
            ptr,
            base == 8 && self.flags & ALT != 0,
            n,
            raw != 0,
        );
        let (pad, z) = int_padding(
            self.width,
            precision,
            n,
            prefix.len(),
            self.flags & (ZERO | LEFT) == ZERO && self.prec.is_none(),
        );
        out.admits(pad + prefix.len() + z + n)?;
        if self.flags & LEFT == 0 {
            out.repeat(b' ', pad)?
        }
        out.bytes(prefix)?;
        // Zeros up to the width, then those of the precision.
        let inner = precision.saturating_sub(n).min(z);
        out.repeat(b'0', z - inner)?;
        out.repeat(b'0', inner)?;
        out.bytes(digits.get(start..).ok_or(EOVERFLOW)?)?;
        if self.flags & LEFT != 0 {
            out.repeat(b' ', pad)?
        }
        Ok(())
    }
}
/// One conversion of a double without flags or width, terminated. The length,
/// or nothing if it does not fit.
pub(super) fn plain(dst: &mut [u8], conv: u8, prec: usize, bits: u64) -> Option<usize> {
    let sp = Spec {
        flags: 0,
        width: 0,
        prec: Some(prec),
        len: 0,
        conv,
    };
    let mut out = Out {
        target: Target::Buffer(dst.as_mut_ptr(), dst.len()),
        len: 0,
    };
    sp.floating(&mut out, bits, true).ok()?;
    out.terminate();
    (out.len < dst.len()).then_some(out.len)
}
/// Copy `n` literal bytes and the escaped percent signs right after them as
/// one piece. False if there is nothing to copy.
fn literal(out: &mut Out<'_>, input: &mut Input, n: usize) -> Result<bool, i32> {
    let start = input.0;
    let mut escapes = 0;
    // SAFETY: the format is terminated, and each pair is checked in order.
    unsafe {
        let at = start.add(n);
        while at.add(2 * escapes).read() == b'%' && at.add(2 * escapes + 1).read() == b'%' {
            escapes += 1;
        }
        input.0 = at.add(2 * escapes);
    }
    // The first `escapes` bytes of the pairs are percent signs.
    out.part(start, n + escapes)?;
    Ok(n + escapes != 0)
}
fn format(out: &mut Out<'_>, fmt: *const u8, args: &mut VaList) -> Res {
    let mut input = Input(fmt);
    loop {
        let start = input.0;
        let (n, delimiter) = unsafe { scan_literal(start, Ghost::assume_new()) };
        if literal(out, &mut input, n)? {
            continue;
        }
        if delimiter == 0 {
            break;
        }
        input.pop();
        let sp = Spec::read(&mut input, args)?;
        out.check()?;
        if conversion(sp.conv, sp.len) == INTEGER && sp.len != super::format_grammar::BIG_L {
            let signed = matches!(sp.conv, b'd' | b'i');
            let v = match sp.len {
                PLAIN | H | HH => args.int()? as u32 as u64,
                _ => args.word()?,
            };
            sp.integer(out, narrow(sp.len, v, signed))?;
            continue;
        }
        if matches!(
            sp.conv,
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A'
        ) && matches!(sp.len, PLAIN | super::format_grammar::L)
        {
            sp.floating(out, args.double_bits()?, true)?;
            continue;
        }
        if sp.len == super::format_grammar::BIG_L && sp.conv != b'n' {
            if matches!(
                sp.conv,
                b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A'
            ) {
                let (sig, se) = args.long_double_bits();
                sp.floating80(out, sig, se)?;
                continue;
            }
            return Err(EINVAL);
        }
        match narrow_wide::route(sp.conv, sp.len) {
            1 => {
                narrow_wide::character(&sp, out, args.int()?)?;
                continue;
            }
            2 => {
                narrow_wide::string(&sp, out, args.pointer()?.cast())?;
                continue;
            }
            _ => {}
        }
        if pos_printf::takes_errno(sp.conv, sp.len) {
            let text = pos_printf::message();
            let n = unsafe { str_len(text, sp.prec.unwrap_or(usize::MAX)) };
            sp.pad_word(out, text, n)?;
            continue;
        }
        if sp.conv == b'n' {
            if !pos_printf::stores_count(sp.len) {
                return Err(EINVAL);
            }
            pos_printf::save_count(args.pointer()?, sp.len, out.len)?;
            continue;
        }
        match conversion(sp.conv, sp.len) {
            POINTER => sp.integer(out, args.pointer()?.expose_provenance() as u64)?,
            CHARACTER => {
                let ch = args.int()? as u8;
                sp.pad_word(out, &ch, 1)?;
            }
            STRING => {
                let mut s = args.pointer()?;
                if s.is_null() {
                    s = c"(null)".as_ptr().cast()
                }
                let n = unsafe { str_len(s, sp.prec.unwrap_or(usize::MAX)) };
                sp.pad_word(out, s, n)?;
            }
            _ => return Err(EINVAL),
        }
    }
    Ok(())
}
type Plan = Result<Option<pos_printf::Plan>, i32>;
/// Positional formats are checked before anything is written, others up to the
/// first argument.
fn plan(fmt: *const u8) -> Plan {
    let plan = if pos_printf::has_dollar(fmt) {
        pos_printf::plan(fmt)?
    } else {
        None
    };
    if plan.is_none() {
        pos_printf::preflight(fmt)?;
    }
    Ok(plan)
}
fn render(target: Target<'_>, fmt: *const u8, mut args: VaList, plan: Plan) -> i32 {
    let mut out = Out { target, len: 0 };
    let result = match plan {
        Ok(Some(plan)) => pos_printf::render(&mut out, fmt, &mut args, plan),
        Ok(None) => format(&mut out, fmt, &mut args),
        Err(error) => Err(error),
    };
    out.terminate();
    match result {
        Ok(()) => out.len as i32,
        Err(e) => fail(e, -1),
    }
}
fn print(f: &File, fmt: *const u8, args: VaList) -> i32 {
    let plan = plan(fmt);
    if let Err(e) = plan {
        return fail(e, -1);
    }
    formatted(f, || render(Target::Stream(f), fmt, args, plan))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vsnprintf(
    dst: *mut u8,
    cap: usize,
    fmt: *const u8,
    args: *const VaList,
) -> i32 {
    render(
        Target::Buffer(dst, cap),
        fmt,
        unsafe { args.read() },
        plan(fmt),
    )
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vfprintf(stream: *const c_void, fmt: *const u8, args: *const VaList) -> i32 {
    let (f, _guard) = unsafe { locked(stream) };
    print(f, fmt, unsafe { args.read() })
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vprintf(fmt: *const u8, args: *const VaList) -> i32 {
    unsafe { vfprintf(ptr::from_ref(&OUTPUT).cast(), fmt, args) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vsprintf(dst: *mut u8, fmt: *const u8, args: *const VaList) -> i32 {
    // The C caller must have provided sufficient storage, including NUL.
    unsafe { vsnprintf(dst, i32::MAX as usize, fmt, args) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vdprintf(fd: i32, fmt: *const u8, args: *const VaList) -> i32 {
    File::borrowed(fd, |f| print(f, fmt, unsafe { args.read() }))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vasprintf(result: *mut *mut u8, fmt: *const u8, args: *const VaList) -> i32 {
    // Unlike a cursor-consuming va_arg call, render receives its own copy
    // each time. Source arguments remain stable across valid two-pass calls.
    let first = unsafe { vsnprintf(ptr::null_mut(), 0, fmt, args) };
    let Some(cap) = super::print_owned::reserve_count(first) else {
        return -1;
    };
    let fresh = unsafe { super::streams::malloc(cap) }.cast::<u8>();
    let second = if fresh.is_null() {
        -1
    } else {
        unsafe { vsnprintf(fresh, cap, fmt, args) }
    };
    let decision = super::print_owned::finish(cap, fresh, second);
    if !decision.discard.is_null() {
        let saved = unsafe { *__errno_location() };
        unsafe { super::streams::free(decision.discard.cast()) };
        super::streams::errno(if decision.overflow { EOVERFLOW } else { saved });
    }
    unsafe { result.write(decision.slot) };
    decision.status
}

#[path = "monetary.rs"]
mod monetary;
// Kept last so that the impl numbering, and with it every x86_64 symbol, is
// unchanged by the split between the two register-save layouts.
impl VaList {
    fn int(&mut self) -> Result<i32, i32> {
        Ok(unsafe { self.slot()?.cast::<i32>().read() })
    }
    fn word(&mut self) -> Result<u64, i32> {
        Ok(unsafe { self.slot()?.cast::<u64>().read() })
    }
    fn pointer(&mut self) -> Result<*const u8, i32> {
        Ok(unsafe { self.slot()?.cast::<*const u8>().read() })
    }
}
