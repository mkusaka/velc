//! Long decimal significands on limbs of nine digits, as musl 1.2.6
//! src/internal/floatscan.c keeps them. The ring is filled first and then
//! scaled in place, so that no other copy of the digits is needed.
//!
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see
//! crates/velc-quad/LICENSE-MUSL.
use vstd::prelude::*;

#[cfg(all(target_arch = "x86_64", not(velc_fp_exact_ieee)))]
#[path = "ring_words.rs"]
#[allow(dead_code)] // Used when the binary80 ring replaces the current workspace.
pub(crate) mod words;

const BILLION: u32 = 1_000_000_000;
const P10S: [u32; 8] = [
    10,
    100,
    1000,
    10000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
];

verus! {
pub(super) const LIMBS: usize = 2048;
pub(super) const MASK: usize = LIMBS - 1;

/// One step of a division by 10^k from the highest limb down. `carry` is what
/// the limb above left over. `unit` limbs of the quotient make up 10^9.
#[inline(always)]
fn divide_step(limb:u32,power:u32,unit:u32,carry:u32)->(r:(u32,u32))
    requires power>0,unit>0,power*unit==1000000000,limb<=1000000000,carry<=1000000000-unit
    ensures limb*unit+carry*1000000000==r.0*1000000000+r.1,
        r.0 as int == limb as int / power as int + carry, r.1 as int == unit * (limb as int % power as int),
        carry<=r.0<=1000000000,limb<1000000000 ==> r.0<1000000000,r.1<=1000000000-unit
{
    let ghost (l,p,u,q,m)=(limb as int,power as int,unit as int,limb as int/power as int,limb as int%power as int);
    proof{
        assert(l==p*q+m&&0<=m<p&&0<=q) by(nonlinear_arith)
            requires p>0,l>=0,q==l/p,m==l%p;
        assert(q<=u&&(l<1000000000 ==> q<u)) by(nonlinear_arith)
            requires l==p*q+m,0<=m,p>0,u>0,p*u==1000000000,l<=1000000000;
        assert(0<=u*m<=1000000000-u) by(nonlinear_arith) requires 0<=m<p,u>0,p*u==1000000000;
        assert(l*u==q*1000000000+u*m) by(nonlinear_arith) requires l==p*q+m,p*u==1000000000;
    }
    (limb/power+carry,unit*(limb%power))
}
/// One step of a multiplication by 2^29 from the lowest limb up. A cell
/// merged at the end of a full ring can exceed the ordinary radix bound.
#[inline(always)]
fn double_step(limb:u32,carry:u32)->(r:(u32,u32))
    requires limb<0x40000000,carry<0x40000000
    ensures limb*536870912+carry==r.1*1000000000+r.0,r.0<=1000000000,r.1<0x40000000,
        ({ let v = limb*536870912int+carry;
            if v > 1_000_000_000 { r.0 as int == v % 1_000_000_000 && r.1 as int == v / 1_000_000_000 }
            else { r.0 as int == v && r.1 == 0 } }),
        r.0==1000000000 ==> r.1==0,
        limb<=1000000000 && carry<=536870912 ==> r.1<=536870912,
{
    assert((limb as u64)<<29==limb as u64*536870912) by(bit_vector) requires limb<0x40000000;
    let v=((limb as u64)<<29)+carry as u64;
    if v>1000000000{((v%1000000000) as u32,(v/1000000000) as u32)}else{(v as u32,0)}
}
/// One step of a division by two or by 2^9 from the highest limb down.
#[inline(always)]
fn halve_step(limb:u32,shift:i32,carry:u32)->(r:(u32,u32))
    requires shift==1||shift==9,limb<0x40000000,
        carry<=1000000000-(if shift==1{500000000int}else{1953125})
    ensures ({let unit=if shift==1{500000000int}else{1953125};
        limb*unit+carry*1000000000==r.0*1000000000+r.1&&r.1<=1000000000-unit}),
        r.0 as int == limb as int / (if shift==1 {2int}else{512}) + carry as int,
        r.1 as int == (if shift==1 {500000000int}else{1953125}) * (limb as int % (if shift==1 {2int}else{512})),
        r.0<0x40000000,
        limb<=1000000000 ==> r.0<=1000000000,limb<1000000000 ==> r.0<1000000000
{
    assert(shift==1 ==> limb>>1u32==limb/2&&limb&1u32==limb%2) by(bit_vector);
    assert(limb>>9u32==limb/512&&limb&511u32==limb%512) by(bit_vector);
    assert(1u32<<1u32==2&&1u32<<9u32==512&&1000000000u32>>1u32==500000000&&1000000000u32>>9u32==1953125) by(bit_vector);
    let s=shift as u32;
    let mask=(1u32<<s)-1;
    let rest=limb&mask;
    let unit=1000000000u32>>s;
    let q=limb>>s;
    proof{
        if shift==1 {
            assert(mask==1);
            assert(rest==(limb&1) && unit==500000000 && q==limb>>1u32) by(bit_vector)
                requires s==1,mask==1,rest==limb&mask,unit==1000000000u32>>s,q==limb>>s;
            assert(rest<=1) by(bit_vector) requires rest==limb&1;
            assert(2*(q as int)+rest==limb);
        } else {
            assert(mask==511);
            assert(rest==(limb&511) && unit==1953125 && q==limb>>9u32) by(bit_vector)
                requires s==9,mask==511,rest==limb&mask,unit==1000000000u32>>s,q==limb>>s;
            assert(rest<=511) by(bit_vector) requires rest==limb&511;
            assert(512*(q as int)+rest==limb);
        }
        let base=if shift==1 {2int}else{512};
        assert(unit*base==1000000000 && rest<base);
        assert(unit*rest<=1000000000-unit) by(nonlinear_arith)
            requires unit*base==1000000000,0<=rest<base,unit>0;
        assert(limb*unit+carry*1000000000==(q as int+carry)*1000000000+unit*rest)
            by(nonlinear_arith) requires limb==q*base+rest,unit*base==1000000000;
    }
    (q+carry,unit*rest)
}

}

/// Digits in the ring, from the first one that is not zero.
pub(super) struct Ring<'a> {
    pub(super) x: &'a mut [u32; LIMBS],
    /// Full limbs, and digits in the one after them.
    limbs: usize,
    digits: u32,
}
verus! {
/// The ring from `first` to `end` holds a number whose radix point is after
/// `D` limbs, times 2^exponent.
pub(super) struct Scaled {
    pub(super) first: usize,
    pub(super) end: usize,
    pub(super) exponent: i32,
}
}
impl<'a> Ring<'a> {
    /// `x` is zero, or the caller filled it by the rule of `push`.
    pub(super) fn new(x: &'a mut [u32; LIMBS], limbs: usize, digits: u32) -> Self {
        Self { x, limbs, digits }
    }
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub(super) fn push(&mut self, d: u32) {
        if self.limbs < LIMBS - 3 {
            let limb = &mut self.x[self.limbs & MASK];
            *limb = *limb * 10 + d;
            self.digits += 1;
            if self.digits == 9 {
                self.limbs += 1;
                self.digits = 0;
            }
        } else if d != 0 {
            self.x[LIMBS - 4] |= 1;
        }
    }

    /// Scale until the integer part is as large as possible, but not more than
    /// `top`. `point` counts the digits in front of the radix point.
    #[inline(always)]
    pub(super) fn scale<const D: usize>(&mut self, point: i32, top: &[u32; D]) -> Scaled {
        let x = &mut *self.x;
        let (mut z, mut j) = (self.limbs, self.digits);
        // Align the incomplete final base 10^9 digit.
        if j != 0 {
            while j < 9 {
                x[z & MASK] = x[z & MASK].wrapping_mul(10);
                j += 1;
            }
            z += 1;
        }
        let mut a = 0usize;
        let mut e2 = 0i32;
        let mut rp = point;

        while x[z.wrapping_sub(1) & MASK] == 0 {
            z -= 1;
        }

        // Align the radix point to a base 10^9 digit boundary.
        if rp % 9 != 0 {
            let rpm9 = if rp >= 0 { rp % 9 } else { rp % 9 + 9 };
            let p10 = P10S.get((8 - rpm9) as usize).copied().unwrap_or(10);
            let p10 = core::num::NonZeroU32::new(p10).unwrap_or(core::num::NonZeroU32::MIN);
            let scale = BILLION / p10;
            let mut carry = 0;
            let mut k = a;
            while k != z {
                (x[k & MASK], carry) = divide_step(x[k & MASK], p10.get(), scale, carry);
                if k == a && x[k & MASK] == 0 {
                    a = (a + 1) & MASK;
                    rp -= 9;
                }
                k += 1;
            }
            if carry != 0 {
                x[z & MASK] = carry;
                z += 1;
            }
            rp += 9 - rpm9;
        }

        // Upscale until the wanted bits are left of the radix point.
        let target = 9 * D as i32;
        while rp < target || rp == target && x[a & MASK] < top[0] {
            let mut carry = 0u32;
            e2 -= 29;
            let mut k = z.wrapping_sub(1) & MASK;
            loop {
                (x[k & MASK], carry) = double_step(x[k & MASK], carry);
                if k == z.wrapping_sub(1) & MASK && k != a && x[k & MASK] == 0 {
                    z = k;
                }
                if k == a {
                    break;
                }
                k = k.wrapping_sub(1) & MASK;
            }
            if carry != 0 {
                rp += 9;
                a = a.wrapping_sub(1) & MASK;
                if a == z {
                    z = z.wrapping_sub(1) & MASK;
                    x[z.wrapping_sub(1) & MASK] |= x[z & MASK];
                }
                x[a & MASK] = carry;
            }
        }

        // Downscale until exactly that many bits are left of the radix point.
        loop {
            let mut carry = 0u32;
            let mut i = 0;
            while i < D {
                let k = (a + i) & MASK;
                if k == z || x[k] < top[i] {
                    i = D;
                    break;
                }
                if x[k] > top[i] {
                    break;
                }
                i += 1;
            }
            if i == D && rp == target {
                break;
            }
            let sh = if rp > 9 + target { 9 } else { 1 };
            e2 += sh;
            let mut k = a;
            while k != z {
                (x[k & MASK], carry) = halve_step(x[k & MASK], sh, carry);
                if k == a && x[k & MASK] == 0 {
                    a = (a + 1) & MASK;
                    rp -= 9;
                }
                k = (k + 1) & MASK;
            }
            if carry != 0 {
                if (z + 1) & MASK != a {
                    x[z & MASK] = carry;
                    z = (z + 1) & MASK;
                } else {
                    x[z.wrapping_sub(1) & MASK] |= 1;
                }
            }
        }
        Scaled {
            first: a,
            end: z,
            exponent: e2,
        }
    }
}
verus! {
/// What follows the integer part in quarters of its unit, where one also
/// stands for less than a half and three for more. The occupied ring is a
/// premise here; the classification does not prove normalization.
pub(super) fn rest<const D:usize>(x:&[u32;LIMBS],s:&Scaled)->(r:u32)
    requires s.first<LIMBS,s.end<LIMBS,D<=LIMBS
    ensures ({
        let tail=(s.first as int + D as int)%(LIMBS as int);
        let last=(tail+1)%(LIMBS as int)==s.end;
        let t=x@[tail];
        r==if tail==s.end {0u32} else if t<500_000_000 {
            if t!=0 || !last {1u32}else{0u32}
        }else if t==500_000_000 && last {2u32}else{3u32}
    })
{
    let at=s.first+D;
    let tail=at&MASK;
    assert(tail==at%2048 && tail<2048) by(bit_vector) requires tail==at&2047;
    if tail==s.end {return 0;}
    let t=x[tail];
    let next=at+1;
    let last=next&MASK==s.end;
    assert(next&2047==tail.wrapping_add(1)%2048) by(bit_vector)
        requires tail==at&2047,next==at.wrapping_add(1);
    match t.cmp(&500_000_000) {
        core::cmp::Ordering::Less => (t!=0 || !last) as u32,
        core::cmp::Ordering::Greater => 3,
        core::cmp::Ordering::Equal => if last {2}else{3},
    }
}
}
