use super::float_fmt::{raise_hex_flags_masked, round_up, rounding};
use super::format_grammar::{ALT, LEFT, PLUS, SPACE, ZERO};
use super::stdio::{Out, Significand, Spec};
use vstd::prelude::*;

const BASE: u32 = 1_000_000_000;
#[cfg(target_arch = "x86_64")]
const SLOTS: usize = 1284;
// 5^16494 times a 113-bit significand has at most 11564 decimal digits.
#[cfg(target_arch = "aarch64")]
const SLOTS: usize = 1286;
const EOVERFLOW: i32 = 75;
const MUL_5_12: u32 = 244140625;
const POWERS: [u32; 9] = [
    1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000,
];

verus! {
fn shifted_limb(a:u32,m:u32,c:u32)->(r:(u32,u32))
    requires a<1_000_000_000, 0<m<=536_870_912, c<m,
    ensures r.0<1_000_000_000, r.1<m,
        r.0 as int+1_000_000_000int*r.1==a as int*m+c
{
    proof {
        assert(a as int*m+c<1_000_000_000int*m) by(nonlinear_arith)
            requires a<1_000_000_000,0<m,c<m;
        assert(1_000_000_000int*m<=536_870_912_000_000_000int) by(nonlinear_arith)
            requires m<=536_870_912;
    }
    let prod=a as u64*m as u64+c as u64;
    ((prod%1_000_000_000) as u32,(prod/1_000_000_000) as u32)
}

fn decimal_carry(value:u32,step:u32)->(r:u32)
    requires value<1_000_000_000,1<=step<=100_000_000,
    ensures r as int==value as int-(value as int%(step as int))+step,
        value<r, r as int<=value as int+step, r<1_100_000_000,
{
    let discarded=value%step;
    assert(discarded<=value) by(bit_vector) requires discarded==value%step,step>0;
    value-discarded+step
}

#[cfg(target_arch = "x86_64")]
fn decimal_shift(raw:u16)->(p:i32)
    requires raw<0x7fff,
    ensures -16445<=p<=16320,
        p as int==if raw==0 {-16445} else {raw as int-16446},
{
    if raw==0 {-16445} else {raw as i32-16446}
}
#[cfg(target_arch = "aarch64")]
fn decimal_shift(raw:u16)->(p:i32)
    requires raw<0x7fff,
    ensures -16494<=p<=16271,
        p as int==if raw==0 {-16494} else {raw as int-16495},
{
    if raw==0 {-16494} else {raw as i32-16495}
}

fn decimal_cut(form:u8,exp:i32,p:i32)->(c:i32)
    requires -5000<=exp<=5000, 0<=p<=2_147_478_646,
    ensures c as int==if form==b'f' {p as int+exp+1} else if form==b'e' {p as int+1} else {p as int},
{
    if form==b'f' {p+exp+1} else if form==b'e' {p+1} else {p}
}

#[cfg(target_arch = "x86_64")]
fn has_seed_tail(sig:u64)->(r:bool)
    ensures r==(sig&0x7_ffff_ffff!=0),
{ sig&0x7_ffff_ffff!=0 }
// The binary128 reference splits the normalized significand after scaling by
// 2^28 as well, so the first conversion is exact for 29 leading bits only.
#[cfg(target_arch = "aarch64")]
fn has_seed_tail(sig:u128)->(r:bool)
    ensures r==(sig&0x7_ffff_ffff_ffff_ffff_ffff_ffffu128!=0),
{ sig&0x7_ffff_ffff_ffff_ffff_ffff_ffffu128!=0 }

fn decimal_notation(form:u8,exp:i32,p:i32)->(sci:bool)
    ensures sci==(form==b'e'||form==b'g'&&(exp< -4||p<=exp)),
{ form==b'e'||form==b'g'&&(exp< -4||p<=exp) }
}

struct Decimal {
    limbs: [u32; SLOTS],
    used: usize,
    digits: usize,
    exp: i32,
    retained: usize,
}
impl Decimal {
    fn init(work: &mut Self, mut frac: Significand, shift: i32) -> Option<()> {
        if frac == 0 {
            return Some(());
        }
        while frac != 0 {
            *work.limbs.get_mut(work.used)? = (frac % Significand::from(BASE)) as u32;
            frac /= Significand::from(BASE);
            work.used += 1;
        }
        let k = if shift < 0 {
            let mut n = -shift;
            while n >= 12 {
                work.mul(MUL_5_12)?;
                n -= 12;
            }
            work.mul(5u32.pow(n as u32))?;
            shift
        } else {
            let mut n = shift;
            while n >= 29 {
                work.mul(1u32 << 29)?;
                n -= 29;
            }
            work.mul(1u32 << (n as u32))?;
            0
        };
        let top = work.limbs.get(work.used - 1)?.checked_ilog10()? as usize + 1;
        work.digits = (work.used - 1) * 9 + top;
        work.retained = work.digits;
        work.exp = work.digits as i32 - 1 + k;
        Some(())
    }
    fn mul(&mut self, m: u32) -> Option<()> {
        let mut carry = 0;
        for slot in self.limbs.get_mut(..self.used)? {
            let (r, c) = shifted_limb(*slot, m, carry);
            *slot = r;
            carry = c;
        }
        if carry != 0 {
            *self.limbs.get_mut(self.used)? = carry;
            self.used += 1;
        }
        Some(())
    }
    fn digit(&self, at: usize) -> u8 {
        if at >= self.retained {
            return 0;
        }
        let q = self.digits - 1 - at;
        (self.limbs.get(q / 9).copied().unwrap_or(0) / POWERS[q % 9] % 10) as u8
    }
    fn round(&mut self, cut: i32, negative: bool) -> Option<bool> {
        let n = cut.max(0) as usize;
        if n >= self.retained || self.used == 0 {
            return Some(false);
        }
        let lead = if cut < 0 { 0 } else { self.digit(n) };
        let from = if cut < 0 { 0 } else { n + 1 };
        let sticky = (from..self.retained).any(|j| self.digit(j) != 0);
        if lead == 0 && !sticky {
            self.retained = n;
            return Some(false);
        }
        let odd = n > 0 && self.digit(n - 1) & 1 != 0;
        let incr = round_up(rounding(), negative, lead, sticky, odd);
        if n == 0 {
            if incr {
                self.exp = self.exp + 1 - cut;
                *self.limbs.get_mut(0)? = 1;
                self.digits = 1;
                self.retained = 1;
            } else {
                self.exp = 0;
                self.retained = 0;
            }
            return Some(true);
        }
        self.retained = n;
        if incr {
            let q = self.digits - n;
            let l = q / 9;
            let p = POWERS[q % 9];
            let a = self.limbs.get_mut(l)?;
            *a = decimal_carry(*a, p);
            if *a > BASE {
                return None;
            }
            let mut at = l;
            while self.limbs.get(at).copied()? == BASE {
                *self.limbs.get_mut(at)? = 0;
                at += 1;
                *self.limbs.get_mut(at)? += 1;
            }
            if at >= self.used
                || self.limbs.get(self.used - 1)?.checked_ilog10()? as usize + 1
                    > (self.digits - 1) % 9 + 1
            {
                self.exp += 1;
                self.digits += 1;
                self.retained = 1;
            }
        }
        Some(true)
    }
    fn trim(&self, mut n: usize) -> usize {
        n = n.min(self.retained);
        while n > 1 && self.digit(n - 1) == 0 {
            n -= 1;
        }
        n.max(1)
    }
    fn emit(&self, out: &mut Out<'_>, mut at: i32, mut n: usize) -> Result<(), i32> {
        if at < 0 {
            let z = n.min((-at) as usize);
            out.repeat(b'0', z)?;
            at += z as i32;
            n -= z;
        }
        if n == 0 {
            return Ok(());
        }
        let mut j = at as usize;
        let live = n.min(self.retained.saturating_sub(j));
        let mut left = live;
        let mut buf = [0u8; 96];
        while left != 0 {
            let take = left.min(buf.len());
            for b in buf.get_mut(..take).ok_or(EOVERFLOW)? {
                *b = b'0' + self.digit(j);
                j += 1;
            }
            out.bytes(buf.get(..take).ok_or(EOVERFLOW)?)?;
            left -= take;
        }
        out.repeat(b'0', n - live)
    }
}

// This large exact-coefficient workspace belongs to its own stack frame.
#[inline(never)]
pub(super) fn decimal80(
    sp: &Spec,
    out: &mut Out<'_>,
    sig: Significand,
    se: u16,
) -> Result<(), i32> {
    let raw = se & 0x7fff;
    let negative = se >> 15 != 0;
    let form = sp.conv.to_ascii_lowercase();
    let alt = sp.flags & ALT != 0;
    let mut p = sp.prec.unwrap_or(6);
    if form == b'g' {
        p = p.max(1);
    }
    if p > 2_147_478_646 {
        return Err(EOVERFLOW);
    }
    let mut d = Decimal {
        limbs: [0; SLOTS],
        used: 0,
        digits: 1,
        exp: 0,
        retained: 0,
    };
    Decimal::init(&mut d, sig, decimal_shift(raw)).ok_or(EOVERFLOW)?;
    let top = d.exp;
    let inexact = d
        .round(decimal_cut(form, d.exp, p as i32), negative)
        .ok_or(EOVERFLOW)?;
    let floating_seed_fraction = sig != 0 && has_seed_tail(sig << sig.leading_zeros());
    raise_hex_flags_masked(raw == 0 && sig != 0, inexact || floating_seed_fraction);
    let sci = decimal_notation(form, d.exp, p as i32);
    let decimals = if form != b'g' {
        p
    } else {
        let keep = if alt { p } else { d.trim(p) };
        if sci {
            keep - 1
        } else {
            (keep as i32 - d.exp - 1).max(0) as usize
        }
    };
    let whole = if sci { 1 } else { (d.exp + 1).max(1) as usize };
    let point = alt || decimals != 0;
    let sign: &[u8] = if negative {
        b"-".as_slice()
    } else if sp.flags & PLUS != 0 {
        b"+"
    } else if sp.flags & SPACE != 0 {
        b" "
    } else {
        b""
    };
    let mut tail = [0u8; 6];
    let mut tail_at = tail.len();
    if sci {
        let mut e = d.exp.unsigned_abs();
        while e > 0 || tail_at > 4 {
            tail_at -= 1;
            *tail.get_mut(tail_at).ok_or(EOVERFLOW)? = b'0' + (e % 10) as u8;
            e /= 10;
        }
        tail_at -= 1;
        *tail.get_mut(tail_at).ok_or(EOVERFLOW)? = if d.exp < 0 { b'-' } else { b'+' };
        tail_at -= 1;
        *tail.get_mut(tail_at).ok_or(EOVERFLOW)? = if sp.conv.is_ascii_uppercase() {
            b'E'
        } else {
            b'e'
        };
    }
    let len = whole + decimals + usize::from(point) + tail.len() - tail_at + sign.len();
    if len > i32::MAX as usize {
        return Err(EOVERFLOW);
    }
    let pad = sp.width.saturating_sub(len);
    let zero = sp.flags & (ZERO | LEFT) == ZERO;
    if !zero && sp.flags & LEFT == 0 {
        out.repeat(b' ', pad)?;
    }
    out.bytes(sign)?;
    if zero {
        out.repeat(b'0', pad)?;
    }
    // Position of the first printed digit among the significant ones.
    let first = if sci { 0 } else { d.exp + 1 - whole as i32 };
    if out.is_stream() {
        let start = first + whole as i32;
        let mut end = d.retained;
        while end != 0 && d.digit(end - 1) == 0 {
            end -= 1;
        }
        let shape = super::fragments::Shape {
            whole,
            point,
            decimals,
            live: (end as i32 - start).max(0) as usize,
            top,
            exponent: sci.then_some(d.exp),
        };
        super::fragments::decimal(out, &shape, &|i| {
            usize::try_from(first + i as i32).map_or(b'0', |i| b'0' + d.digit(i))
        })?;
    } else {
        d.emit(out, first, whole)?;
        if point {
            out.bytes(b".")?;
        }
        if decimals > 0 {
            d.emit(out, first + whole as i32, decimals)?;
        }
    }
    out.bytes(tail.get(tail_at..).ok_or(EOVERFLOW)?)?;
    if sp.flags & LEFT != 0 {
        out.repeat(b' ', pad)?;
    }
    Ok(())
}
