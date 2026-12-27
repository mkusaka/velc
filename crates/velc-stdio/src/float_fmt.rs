use vstd::prelude::*;
/// The longest text is hexadecimal with a sign, 28 places and an exponent.
pub const CAP: usize = 48;
verus! {
pub(super) fn round_up(mode:u16,negative:bool,first:u8,tail:bool,odd:bool)->(r:bool)
 ensures r==(if mode==1{negative&&(first!=0||tail)}
    else if mode==2{!negative&&(first!=0||tail)}
    else if mode==3{false}
    else{first>5||(first==5&&(tail||odd))}),
{
 let residual=first!=0||tail;
 if mode==1{negative&&residual}
 else if mode==2{!negative&&residual}
 else if mode==3{false}
 else{first>5 || first==5&&(tail||odd)}
}
#[cfg(target_arch = "x86_64")]
#[allow(clippy::manual_range_contains,clippy::manual_is_multiple_of)]
pub fn fp_slot(offset:u32)->(r:Option<(usize,u32,bool)>)
 ensures r.is_some()==(48<=offset<=176 && offset%16==0),
         r.is_some() ==> {
            let (at,next,stack)=r.unwrap();
            stack==(offset==176) && (stack ==> at==0 && next==176) &&
            (!stack ==> at==offset&&next==offset+16&&next<=176)
         },
{
 if offset<48||offset>176||offset%16!=0{None}
 else if offset==176{Some((0,176,true))}
 else{Some((offset as usize,offset+16,false))}
}
#[inline(always)]
fn round_hex(value:u64,shift:u32,mode:u16,negative:bool)->(r:u64)
 requires shift>0,shift<=52,value < 9_007_199_254_740_992u64,
 ensures r<9_007_199_254_740_993u64, {
   let top=value>>shift;
   let remainder=value&(((1u64<<shift)-1) as u64);
   let halfway=(1u64<<shift)/2;
   let inc= if mode==1 {negative&&remainder!=0}
      else if mode==2 {!negative&&remainder!=0}
      else if mode==3 {false}
      else {remainder>halfway || remainder==halfway && top&1!=0};
   r as int==top as int + if inc{1int}else{0int}
 },
{
 let step=1u64<<shift;
 assert(2<=step<=4_503_599_627_370_496u64) by(bit_vector) requires 1<=shift<=52, step==1u64<<shift;
 let truncated=value>>shift;
 let residual=value&(step-1);
 let half=step/2;
 let bigger=residual>half;
 let tie=residual==half;
 assert(truncated<=value) by(bit_vector) requires truncated==value>>shift,shift<=52;
 let digit=if bigger {6}else if tie{5}else if residual!=0{1}else{0};
 truncated+if round_up(mode,negative,digit,false,truncated&1!=0){1}else{0}
}

#[inline(always)]
fn hex_shift(precision:u32)->(r:u32)
 requires precision<=13,
 ensures r==4*(13-precision),r<=52
{4*(13-precision)}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn masked_flags(control:u16,denormal:bool,fraction:bool)->(r:(bool,bool))
 ensures r.0==(denormal&&control&2!=0),r.1==(fraction&&control&0x20!=0),
{(denormal&&control&2!=0,fraction&&control&0x20!=0)}

fn signaling64(frac:u64)->(r:bool)
    requires frac < 4_503_599_627_370_496u64
    ensures r==(0<frac<2_251_799_813_685_248u64)
{frac>0 && frac<2_251_799_813_685_248u64}

}
pub struct Repr {
    storage: [u8; CAP],
    pub n: usize,
    pub negative: bool,
    pub ordinary: bool,
    /// Zeros after the last hexadecimal digit, which are not in the text.
    pub(super) zeros: usize,
    /// Decimal exponent before rounding, zero for a zero.
    pub(super) top: i32,
}
impl Repr {
    pub(super) fn empty() -> Self {
        Self {
            storage: [0; CAP],
            n: 0,
            negative: false,
            ordinary: false,
            zeros: 0,
            top: 0,
        }
    }
    pub(super) fn emit(&mut self, b: u8) -> Option<()> {
        *self.storage.get_mut(self.n)? = b;
        self.n += 1;
        Some(())
    }
    pub fn bytes(&self) -> &[u8] {
        self.storage.get(..self.n).unwrap_or_default()
    }
}
pub(super) fn hex_digit(n: u8, upper: bool) -> u8 {
    if n < 10 {
        b'0' + n
    } else if upper {
        b'A' + (n - 10)
    } else {
        b'a' + (n - 10)
    }
}
fn render_hex(
    out: &mut Repr,
    raw: i32,
    frac: u64,
    precision: Option<usize>,
    alt: bool,
    upper: bool,
) -> Option<()> {
    let (mut digits, exp) = if raw != 0 {
        (frac | (1u64 << 52), raw - 1023)
    } else if frac == 0 {
        (0, 0)
    } else {
        let leading = 63 - frac.leading_zeros();
        (frac << (52 - leading), leading as i32 - 1074)
    };
    let mut p = out.places(precision, 13);
    let has_fraction = digits & ((1u64 << 52) - 1) != 0;
    raise_hex_flags_masked(raw == 0 && frac != 0, has_fraction);
    if p < 13 {
        let shift = hex_shift(p as u32);
        digits = round_hex(digits, shift, rounding(), out.negative) << shift;
    }
    if precision.is_none() {
        while p != 0 && (digits >> (4 * (13 - p))) & 15 == 0 {
            p -= 1;
        }
    }
    out.emit(b'0')?;
    out.emit(if upper { b'X' } else { b'x' })?;
    out.emit(hex_digit((digits >> 52) as u8, upper))?;
    if p != 0 || alt {
        out.emit(b'.')?;
    }
    for i in 1..=p {
        out.emit(hex_digit(((digits >> (4 * (13 - i))) & 15) as u8, upper))?;
    }
    out.emit(if upper { b'P' } else { b'p' })?;
    out.emit(if exp < 0 { b'-' } else { b'+' })?;
    let e = exp.unsigned_abs();
    if e >= 1000 {
        out.emit(b'0' + (e / 1000) as u8)?;
    }
    if e >= 100 {
        out.emit(b'0' + ((e / 100) % 10) as u8)?;
    }
    if e >= 10 {
        out.emit(b'0' + ((e / 10) % 10) as u8)?;
    }
    out.emit(b'0' + (e % 10) as u8)
}
// An ordinary masked x87 addition records only the precision sticky flag.
// Do not write control registers or change MXCSR. The helper is intentionally
// not used when precision traps are enabled: trap parity is outside scope.
#[cfg(target_arch = "x86_64")]
pub(super) fn raise_hex_flags_masked(denormal: bool, fraction: bool) {
    if !denormal && !fraction {
        return;
    }
    let mut control = 0u16;
    unsafe {
        core::arch::asm!("fnstcw [{}]",in(reg) &mut control, options(nostack));
    }
    let (load_denormal, raise_precision) = masked_flags(control, denormal, fraction);
    if load_denormal {
        let tiny = f64::from_bits(1);
        // Loading a binary64 denormal to x87 extended precision adds its
        // masked operand status without underflowing or changing controls.
        unsafe {
            core::arch::asm!("fld qword ptr [{}]","fstp st(0)",in(reg) &tiny,
            out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
            out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            options(nostack));
        }
    }
    if !raise_precision {
        return;
    }
    let tiny: f64 = f64::from_bits((1023u64 - 100) << 52);
    // The operands and result are finite normals, and one plus 2^-100
    // is not representable at any normal x87 precision-control setting.
    unsafe {
        core::arch::asm!(
            "fld1",
            "fld qword ptr [{tiny}]",
            "faddp st(1), st(0)",
            "fstp st(0)",
            tiny=in(reg) &tiny,
            out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
            out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            options(nostack),
        );
    }
}
// The AArch64 default environment has no denormal-operand status, so only an
// inexact conversion is observable. A real addition records it in FPSR.
#[cfg(target_arch = "aarch64")]
pub(super) fn raise_hex_flags_masked(_denormal: bool, fraction: bool) {
    if fraction {
        let tiny = f64::from_bits((1023u64 - 100) << 52);
        // SAFETY: finite normal operands; only the inexact status is recorded.
        unsafe {
            core::arch::asm!("fadd {t:d}, {o:d}, {t:d}", t = inout(vreg) tiny => _,
                o = in(vreg) 1.0f64, options(nostack));
        }
    }
}

#[cfg(target_arch = "x86_64")]
pub(super) fn rounding() -> u16 {
    let mut x = 0u16;
    // SysV x87 control word is the rounding source for long-double arithmetic.
    unsafe { core::arch::asm!("fnstcw [{}]",in(reg) &mut x,options(nostack)) }
    (x >> 10) & 3
}
/// Current rounding in the shared encoding: 0 nearest, 1 down, 2 up, 3 zero.
#[cfg(target_arch = "aarch64")]
pub(super) fn rounding() -> u16 {
    let control: u64;
    // SAFETY: FPCR is readable at EL0.
    unsafe { core::arch::asm!("mrs {}, fpcr", out(reg) control, options(nostack, preserves_flags)) }
    [0, 2, 1, 3][(control >> 22) as usize & 3]
}
#[cfg(target_arch = "x86_64")]
fn wide_signaling_load(bits: u64) {
    let mut control = 0u16;
    unsafe {
        core::arch::asm!("fnstcw [{}]",in(reg) &mut control,options(nostack));
    }
    if control & 1 == 0 {
        return;
    }
    // Only a previously identified binary64 sNaN in the usual masked
    // environment. Don't mutate the control word or MXCSR.
    unsafe {
        core::arch::asm!("fld qword ptr [{}]","fstp st(0)",in(reg) &bits,
            out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
            out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
            options(nostack));
    }
}
#[cfg(target_arch = "aarch64")]
fn wide_signaling_load(_bits: u64) {
    raise80_invalid();
}
// Hexadecimal and special values of a double, and nothing else.
// Write directly to the caller's sole representation slot. Returning
// Option<Repr> by value can reserve several large copies across call frames.
#[inline(never)]
pub(super) fn render_into(
    out: &mut Repr,
    bits: u64,
    conv: u8,
    precision: Option<usize>,
    alt: bool,
) -> Option<()> {
    let raw = ((bits >> 52) & 2047) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let upper = conv.is_ascii_uppercase();
    out.n = 0;
    out.negative = bits >> 63 != 0;
    out.ordinary = raw != 2047;
    if raw == 2047 {
        if signaling64(frac) {
            wide_signaling_load(bits);
        }
        let rep = match (frac == 0, upper) {
            (true, true) => b"INF",
            (true, false) => b"inf",
            (false, true) => b"NAN",
            _ => b"nan",
        };
        for &b in rep {
            out.emit(b)?;
        }
        return Some(());
    }
    render_hex(out, raw, frac, precision, alt, upper)
}

verus! {
#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn stack_alignment80(low:u8)->(pad:usize)
    requires low<16,
    ensures pad<16, (low+pad)%16==0,
{
    if low==0 {0} else {16-low as usize}
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn hex_discard80(places:u32)->(shift:u32)
    requires places<16,
    ensures shift==63-4*places, 3<=shift<=63,
{63-4*places}

// Uses u128 at the caller: rounding 1.fff... can produce a leading 2
// with an unchanged exponent (the pinned hexadecimal spelling).
#[cfg(target_arch = "x86_64")]
fn rounded80(value:u64,shift:u32,mode:u16,negative:bool)->(r:u64)
    requires 3<=shift<=63,
    ensures {
        let step=1u64<<shift;
        let rem=value & ((step-1) as u64);
        let top=value>>shift;
        let inc=if mode==1 {negative&&rem!=0}
          else if mode==2 {!negative&&rem!=0}
          else if mode==3 {false}
          else {rem>(step>>1)||rem==(step>>1)&&top&1!=0};
        r as int==top as int+if inc {1int} else {0int}
    },
{
    let step=1u64<<shift;
    assert(step>0) by(bit_vector) requires step==1u64<<shift,3<=shift<=63;
    let rem=value&(step-1);
    let top=value>>shift;
    assert(top<=0x1fff_ffff_ffff_ffffu64) by(bit_vector) requires top==value>>shift,3<=shift<=63;
    let inc=if mode==1 {negative&&rem!=0}
        else if mode==2 {!negative&&rem!=0}
        else if mode==3 {false}
        else {rem>(step>>1)||rem==(step>>1)&&top&1!=0};
    top+if inc{1}else{0}
}

#[cfg(target_arch = "x86_64")]
fn exponent80(raw:u16,norm:u32,nonzero:bool)->(e:i32)
    requires raw<0x7fff, norm<64,
    ensures -16445<=e<=16383,
        e==if !nonzero {0} else if raw==0 { -16382 - norm as int } else {raw as int-16383},
{
    if !nonzero {0} else if raw==0 {-16382-norm as i32} else {raw as i32-16383}
}
}

#[cfg(target_arch = "x86_64")]
pub(super) fn render80_into(
    out: &mut Repr,
    sig: u64,
    sign_exponent: u16,
    conv: u8,
    precision: Option<usize>,
    alt: bool,
) -> Option<()> {
    let negative = sign_exponent >> 15 != 0;
    let raw = sign_exponent & 0x7fff;
    let upper = conv.is_ascii_uppercase();
    out.n = 0;
    out.negative = negative;
    out.ordinary = raw != 0x7fff;
    if !out.ordinary {
        let tail = match (sig == 1u64 << 63, upper) {
            (true, true) => b"INF",
            (true, false) => b"inf",
            (false, true) => b"NAN",
            (false, false) => b"nan",
        };
        // Comparisons in the native formatter raise invalid for signaling
        // NaNs. Only mask-valid, canonical SysV input encodings are claimed.
        if sig & 0x4000_0000_0000_0000 == 0 && sig != 1u64 << 63 {
            raise80_invalid();
        }
        out.bytes_into(tail)?;
        return Some(());
    }
    let leading = if sig == 0 { 0 } else { sig.leading_zeros() };
    let exp = exponent80(raw, leading, sig != 0);
    let sig = sig << leading;
    let mut p = out.places(precision, 16);
    raise_hex_flags_masked(raw == 0 && sig != 0, sig << 1 != 0);
    let packed = if p < 16 {
        let sh = hex_discard80(p as u32);
        (rounded80(sig, sh, rounding(), negative) as u128) << (sh + 1)
    } else {
        (sig as u128) << 1
    };
    if precision.is_none() {
        while p != 0 && (packed >> (4 * (16 - p))) & 15 == 0 {
            p -= 1;
        }
    }
    out.bytes_into(if upper { b"0X" } else { b"0x" })?;
    out.emit(hex_digit((packed >> 64) as u8, upper))?;
    if p != 0 || alt {
        out.emit(b'.')?;
    }
    for i in 1..=p {
        out.emit(hex_digit(((packed >> (4 * (16 - i))) & 15) as u8, upper))?;
    }
    out.emit(if upper { b'P' } else { b'p' })?;
    out.emit(if exp < 0 { b'-' } else { b'+' })?;
    let e = exp.unsigned_abs();
    for scale in [10000, 1000, 100, 10, 1] {
        if e >= scale || scale == 1 {
            out.emit(b'0' + ((e / scale) % 10) as u8)?;
        }
    }
    Some(())
}
impl Repr {
    /// How many of the `all` hexadecimal places to write as text.
    pub(super) fn places(&mut self, precision: Option<usize>, all: usize) -> usize {
        let p = precision.unwrap_or(all);
        self.zeros = p.saturating_sub(all);
        p.min(all)
    }
    pub(super) fn bytes_into(&mut self, s: &[u8]) -> Option<()> {
        for &b in s {
            self.emit(b)?;
        }
        Some(())
    }
}
#[cfg(target_arch = "x86_64")]
fn raise80_invalid() {
    let mut cw = 0u16;
    unsafe {
        core::arch::asm!("fnstcw [{}]",in(reg) &mut cw,options(nostack));
        if cw & 1 != 0 {
            core::arch::asm!(
                "fldz",
                "fldz",
                "fdivp st(1), st(0)",
                "fstp st(0)",
                out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                options(nostack)
            );
        }
    }
}
#[cfg(target_arch = "aarch64")]
pub(super) fn raise80_invalid() {
    // SAFETY: zero divided by zero only records the invalid status.
    unsafe {
        core::arch::asm!("fdiv {z:d}, {z:d}, {z:d}", z = inout(vreg) 0.0f64 => _, options(nostack));
    }
}
