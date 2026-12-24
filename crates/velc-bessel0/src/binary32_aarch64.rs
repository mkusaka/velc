//! AArch64 Bessel functions of orders zero and one, binary32.
//!
//! Adapted from pinned musl v1.2.6 src/math/j0f.c and src/math/j1f.c
//! (FreeBSD e_j0f.c and e_j1f.c). Copyright (C) 1993 by Sun Microsystems, Inc.
//! Permission to use, copy, modify, and distribute this software is freely
//! granted, provided that this notice is preserved.
//! The source operation order is kept and nothing is contracted.
use super::bessel0_band32 as band;
use crate::arch::fp::{D, S, hold, narrow, opaque32, widen};

unsafe extern "C" {
    fn sinf(x: f32) -> f32;
    fn cosf(x: f32) -> f32;
    fn logf(x: f32) -> f32;
    fn sqrtf(x: f32) -> f32;
}
macro_rules! owned {
    ($($name:ident = $c:ident;)*) => {$(
        #[inline(always)]
        fn $name(x: S) -> S {
            // SAFETY: These libm functions accept every input.
            S(unsafe { $c(opaque32(x.0)) })
        }
    )*};
}
owned! {
    sin = sinf;
    cos = cosf;
    log = logf;
    sqrt = sqrtf;
}

const INVSQRTPI: S = S::bits(0x3f106ebb);
const TPI: S = S::bits(0x3f22f983);
const R0: [S; 4] = [
    S::bits(0x3c800000),
    S::bits(0xb947352e),
    S::bits(0x35f58e88),
    S::bits(0xb19eaf3c),
];
const S0: [S; 4] = [
    S::bits(0x3c7fe744),
    S::bits(0x38f53697),
    S::bits(0x3509daa6),
    S::bits(0x30a045e8),
];
const U0: [S; 7] = [
    S::bits(0xbd9726b5),
    S::bits(0x3e34e80d),
    S::bits(0xbc626746),
    S::bits(0x39b62a69),
    S::bits(0xb67ff53c),
    S::bits(0x32a802ba),
    S::bits(0xae2f21eb),
];
const V0: [S; 4] = [
    S::bits(0x3c509385),
    S::bits(0x389f65e0),
    S::bits(0x348b216c),
    S::bits(0x2ff280c2),
];
const R1: [S; 4] = [
    S::bits(0xbd800000),
    S::bits(0x3ab86cfd),
    S::bits(0xb7862e36),
    S::bits(0x335557d2),
];
const S1: [S; 5] = [
    S::bits(0x3c9ce859),
    S::bits(0x3942fab6),
    S::bits(0x359dffc2),
    S::bits(0x31ad6446),
    S::bits(0x2d59567e),
];
const U1: [S; 5] = [
    S::bits(0xbe48c331),
    S::bits(0x3d4e9e3c),
    S::bits(0xbafaaf2a),
    S::bits(0x37c5581c),
    S::bits(0xb3c56003),
];
const V1: [S; 5] = [
    S::bits(0x3ca3286a),
    S::bits(0x3954644b),
    S::bits(0x35b602d4),
    S::bits(0x31d5f8eb),
    S::bits(0x2d9281cf),
];
// Indexed by band: [2, 2.857), [2.857, 4.547), [4.547, 8), [8, inf).
const PR0: [[S; 6]; 4] = [
    [
        S::bits(0xb3be98b7),
        S::bits(0xbd8ffb12),
        S::bits(0xbfb9b1cc),
        S::bits(0xc0f4579f),
        S::bits(0xc1331736),
        S::bits(0xc04ef40d),
    ],
    [
        S::bits(0xb12f081b),
        S::bits(0xbd8fffb8),
        S::bits(0xc01a2d95),
        S::bits(0xc1afba52),
        S::bits(0xc2685112),
        S::bits(0xc1fb9565),
    ],
    [
        S::bits(0xad48c58a),
        S::bits(0xbd8fffff),
        S::bits(0xc0851b88),
        S::bits(0xc287597b),
        S::bits(0xc3a59d9b),
        S::bits(0xc3ad3779),
    ],
    [
        S::bits(0x00000000),
        S::bits(0xbd900000),
        S::bits(0xc1014e86),
        S::bits(0xc3808814),
        S::bits(0xc51b5376),
        S::bits(0xc5a4285a),
    ],
];
const PS0: [[S; 5]; 4] = [
    [
        S::bits(0x41b1c32d),
        S::bits(0x430834f0),
        S::bits(0x43873c32),
        S::bits(0x4319e01a),
        S::bits(0x416a859a),
    ],
    [
        S::bits(0x420f6c94),
        S::bits(0x43b4c1ca),
        S::bits(0x44953373),
        S::bits(0x448cffe6),
        S::bits(0x432d94b8),
    ],
    [
        S::bits(0x42730408),
        S::bits(0x44836813),
        S::bits(0x45bad7c4),
        S::bits(0x461665c8),
        S::bits(0x451660ee),
    ],
    [
        S::bits(0x42e91198),
        S::bits(0x456f9beb),
        S::bits(0x471e95db),
        S::bits(0x47e4087c),
        S::bits(0x473a0bba),
    ],
];
const QR0: [[S; 6]; 4] = [
    [
        S::bits(0x342189db),
        S::bits(0x3d95f62a),
        S::bits(0x3fffc4bf),
        S::bits(0x4167edfd),
        S::bits(0x41fd5471),
        S::bits(0x4182058c),
    ],
    [
        S::bits(0x3196681b),
        S::bits(0x3d95ff70),
        S::bits(0x405607e3),
        S::bits(0x422a7cc5),
        S::bits(0x432acedf),
        S::bits(0x4326bbe4),
    ],
    [
        S::bits(0x2da1ec79),
        S::bits(0x3d95ffff),
        S::bits(0x40babd86),
        S::bits(0x43071c90),
        S::bits(0x448067cd),
        S::bits(0x44f8bf4b),
    ],
    [
        S::bits(0x00000000),
        S::bits(0x3d960000),
        S::bits(0x413c4a93),
        S::bits(0x440b6b19),
        S::bits(0x460a6cca),
        S::bits(0x471096a0),
    ],
];
const QS0: [[S; 6]; 4] = [
    [
        S::bits(0x41f2ecb8),
        S::bits(0x4386ac8f),
        S::bits(0x44533229),
        S::bits(0x445cbbe5),
        S::bits(0x4354aa98),
        S::bits(0xc0a9f358),
    ],
    [
        S::bits(0x42430916),
        S::bits(0x44316c1c),
        S::bits(0x4567825f),
        S::bits(0x45c9e367),
        S::bits(0x451d4557),
        S::bits(0xc3153f59),
    ],
    [
        S::bits(0x42a58da0),
        S::bits(0x4501dd07),
        S::bits(0x46933e94),
        S::bits(0x475daf1d),
        S::bits(0x470c88c1),
        S::bits(0xc5a752be),
    ],
    [
        S::bits(0x4323c6aa),
        S::bits(0x45fd12c2),
        S::bits(0x480b3293),
        S::bits(0x49441ed4),
        S::bits(0x494d3359),
        S::bits(0xc8a7eb69),
    ],
];
const PR1: [[S; 6]; 4] = [
    [
        S::bits(0x33e74ea8),
        S::bits(0x3deffa16),
        S::bits(0x401795c0),
        S::bits(0x4143e1bc),
        S::bits(0x418d8d41),
        S::bits(0x40a25a4d),
    ],
    [
        S::bits(0x314fe10d),
        S::bits(0x3defffab),
        S::bits(0x407bb5e7),
        S::bits(0x420c7a45),
        S::bits(0x42b61c2a),
        S::bits(0x42423c7c),
    ],
    [
        S::bits(0x2d68333f),
        S::bits(0x3defffff),
        S::bits(0x40d9b023),
        S::bits(0x42d89dca),
        S::bits(0x440168b7),
        S::bits(0x44042dc6),
    ],
    [
        S::bits(0x00000000),
        S::bits(0x3df00000),
        S::bits(0x4153d4ea),
        S::bits(0x43ce06a3),
        S::bits(0x45722bed),
        S::bits(0x45f753d6),
    ],
];
const PS1: [[S; 5]; 4] = [
    [
        S::bits(0x41ab7dec),
        S::bits(0x42fa9499),
        S::bits(0x436846c7),
        S::bits(0x42eb5bd7),
        S::bits(0x4105d590),
    ],
    [
        S::bits(0x420b2a4d),
        S::bits(0x43a86198),
        S::bits(0x4482dbe3),
        S::bits(0x445eb3ed),
        S::bits(0x42cf936c),
    ],
    [
        S::bits(0x426d1f55),
        S::bits(0x4477d9b1),
        S::bits(0x45a74a23),
        S::bits(0x45f52586),
        S::bits(0x44bc0180),
    ],
    [
        S::bits(0x42e46a2c),
        S::bits(0x45642ee5),
        S::bits(0x47105c35),
        S::bits(0x47bea166),
        S::bits(0x46f0a88b),
    ],
];
const QR1: [[S; 6]; 4] = [
    [
        S::bits(0xb43f8932),
        S::bits(0xbdd1f475),
        S::bits(0xc0302423),
        S::bits(0xc19d4f16),
        S::bits(0xc2294d1f),
        S::bits(0xc1aaf9b2),
    ],
    [
        S::bits(0xb1ae7d4f),
        S::bits(0xbdd1ff5b),
        S::bits(0xc0938612),
        S::bits(0xc267638e),
        S::bits(0xc3643e9a),
        S::bits(0xc35b35cb),
    ],
    [
        S::bits(0xadb7d219),
        S::bits(0xbdd1fffe),
        S::bits(0xc100e736),
        S::bits(0xc337ab6b),
        S::bits(0xc4aba633),
        S::bits(0xc523471c),
    ],
    [
        S::bits(0x00000000),
        S::bits(0xbdd20000),
        S::bits(0xc1822c8d),
        S::bits(0xc43de683),
        S::bits(0xc639273a),
        S::bits(0xc73d3683),
    ],
];
const QS1: [[S; 6]; 4] = [
    [
        S::bits(0x41ec4454),
        S::bits(0x437cfb47),
        S::bits(0x443d602e),
        S::bits(0x4438d92a),
        S::bits(0x431bf2f2),
        S::bits(0xc09eb437),
    ],
    [
        S::bits(0x423ea91e),
        S::bits(0x4428775e),
        S::bits(0x45534272),
        S::bits(0x45ad5dd5),
        S::bits(0x44ede3d0),
        S::bits(0xc3073381),
    ],
    [
        S::bits(0x42a28d98),
        S::bits(0x44f8f98f),
        S::bits(0x468878f8),
        S::bits(0x4742bb6d),
        S::bits(0x46da5826),
        S::bits(0xc5937978),
    ],
    [
        S::bits(0x43216537),
        S::bits(0x45f48b17),
        S::bits(0x4802bcd6),
        S::bits(0x492fb29c),
        S::bits(0x4922be94),
        S::bits(0xc88fcb48),
    ],
];

#[inline(always)]
fn high(x: S) -> u32 {
    x.0.to_bits()
}
/// `c[0] + z*(c[1] + z*(...))`, innermost term last.
#[inline(always)]
fn poly<const N: usize>(z: S, c: &[S; N]) -> S {
    let mut r = c[N - 1];
    let mut i = N - 1;
    while i > 0 {
        i -= 1;
        r = c[i] + z * r;
    }
    r
}
const ONE: S = S(1.0);

fn ratio<const N: usize>(x: S, r: &[[S; 6]; 4], s: &[[S; N]; 4]) -> S {
    let k = (band(high(x)) & 3) as usize;
    let z = ONE / (x * x);
    poly(z, &r[k]) / (ONE + z * poly(z, &s[k]))
}
fn pzero(x: S) -> S {
    ONE + ratio(x, &PR0, &PS0)
}
fn qzero(x: S) -> S {
    (S(-0.125) + ratio(x, &QR0, &QS0)) / x
}
fn pone(x: S) -> S {
    ONE + ratio(x, &PR1, &PS1)
}
fn qone(x: S) -> S {
    (S(0.375) + ratio(x, &QR1, &QS1)) / x
}

// Phase combination for |x| >= 2. The cosine identity avoids cancellation in
// whichever of sin(x) +- cos(x) is small; huge x would overflow 2*x.
fn common0(ix: u32, x: S, y0: bool) -> S {
    let s = sin(x);
    let mut c = cos(x);
    if y0 {
        c = -c;
    }
    let mut cc = s + c;
    if ix < 0x7f000000 {
        let mut ss = s - c;
        let z = -cos(S(2.0) * x);
        if (s * c).0 < 0.0 {
            cc = z / ss;
        } else {
            ss = z / cc;
        }
        if ix < 0x58800000 {
            if y0 {
                ss = -ss;
            }
            cc = pzero(x) * cc - qzero(x) * ss;
        }
    }
    INVSQRTPI * cc / sqrt(x)
}

// Unlike order zero, the source evaluates this combination in binary64.
fn common1(ix: u32, x: S, y1: bool, negative: bool) -> S {
    let up = |v: S| D(widen(v.0));
    let mut s = up(sin(x));
    if y1 {
        s = -s;
    }
    let c = up(cos(x));
    let mut cc = s - c;
    if ix < 0x7f000000 {
        let mut ss = -s - c;
        let z = up(cos(S(2.0) * x));
        if (s * c).0 > 0.0 {
            cc = z / ss;
        } else {
            ss = z / cc;
        }
        if ix < 0x58800000 {
            if y1 {
                ss = -ss;
            }
            cc = up(pone(x)) * cc - up(qone(x)) * ss;
        }
    }
    if negative {
        cc = -cc;
    }
    S(narrow((up(INVSQRTPI) * cc / up(sqrt(x))).0))
}

fn kernel_j0(x: S) -> S {
    let ix = high(x) & 0x7fffffff;
    if ix >= 0x7f800000 {
        return ONE / (x * x);
    }
    let mut x = x.abs();
    if ix >= 0x40000000 {
        return common0(ix, x, false);
    }
    if ix >= 0x3a000000 {
        let z = x * x;
        let r = z * poly(z, &R0);
        let s = ONE + z * poly(z, &S0);
        let half = x / S(2.0);
        return (ONE + half) * (ONE - half) + z * (r / s);
    }
    if ix >= 0x21800000 {
        x = S(0.25) * x * x;
    }
    ONE - x
}

fn kernel_j1(x: S) -> S {
    let ix = high(x);
    let negative = ix >> 31 != 0;
    let ix = ix & 0x7fffffff;
    if ix >= 0x7f800000 {
        return ONE / (x * x);
    }
    if ix >= 0x40000000 {
        return common1(ix, x.abs(), false, negative);
    }
    let z = if ix >= 0x39000000 {
        let z = x * x;
        S(0.5) + z * poly(z, &R1) / (ONE + z * poly(z, &S1))
    } else {
        S(0.5)
    };
    z * x
}

// Shared domain handling of y0 and y1.
#[inline(always)]
fn y_special(x: S) -> Option<S> {
    let w = hold(u64::from(x.0.to_bits())) as u32;
    if w << 1 == 0 {
        Some(S(-1.0) / S(0.0))
    } else if w >> 31 != 0 {
        Some(S(0.0) / S(0.0))
    } else if high(x) >= 0x7f800000 {
        Some(ONE / x)
    } else {
        None
    }
}

fn kernel_y0(x: S) -> S {
    if let Some(r) = y_special(x) {
        return r;
    }
    let ix = high(x);
    if ix >= 0x40000000 {
        return common0(ix, x, true);
    }
    if ix >= 0x39000000 {
        let z = x * x;
        let u = poly(z, &U0);
        let v = ONE + z * poly(z, &V0);
        return u / v + TPI * (kernel_j0(x) * log(x));
    }
    U0[0] + TPI * log(x)
}

fn kernel_y1(x: S) -> S {
    if let Some(r) = y_special(x) {
        return r;
    }
    let ix = high(x);
    if ix >= 0x40000000 {
        return common1(ix, x, true, false);
    }
    if ix < 0x33000000 {
        return -TPI / x;
    }
    let z = x * x;
    let u = poly(z, &U1);
    let v = ONE + z * poly(z, &V1);
    x * (u / v) + TPI * (kernel_j1(x) * log(x) - ONE / x)
}

#[unsafe(no_mangle)]
pub extern "C" fn j0f(x: f32) -> f32 {
    kernel_j0(S(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn j1f(x: f32) -> f32 {
    kernel_j1(S(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn y0f(x: f32) -> f32 {
    kernel_y0(S(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn y1f(x: f32) -> f32 {
    kernel_y1(S(x)).0
}
