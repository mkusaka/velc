//! AArch64 Bessel functions of orders zero and one, binary64.
//!
//! Adapted from pinned musl v1.2.6 src/math/j0.c and src/math/j1.c
//! (FreeBSD e_j0.c and e_j1.c). Copyright (C) 1993 by Sun Microsystems, Inc.
//! Permission to use, copy, modify, and distribute this software is freely
//! granted, provided that this notice is preserved.
//! The source operation order is kept and nothing is contracted.
use super::bessel0_band as band;
use crate::arch::fp::{D, fpcr, hold, opaque64};

mod c {
    unsafe extern "C" {
        pub(super) fn sin(x: f64) -> f64;
        pub(super) fn cos(x: f64) -> f64;
        pub(super) fn log(x: f64) -> f64;
        pub(super) fn sqrt(x: f64) -> f64;
    }
}
macro_rules! owned {
    ($($name:ident)*) => {$(
        #[inline(always)]
        fn $name(x: D) -> D {
            // SAFETY: These libm functions accept every input.
            D(unsafe { c::$name(opaque64(x.0)) })
        }
    )*};
}
owned! { sin cos log sqrt }

const INVSQRTPI: D = D::bits(0x3fe20dd750429b6d);
const TPI: D = D::bits(0x3fe45f306dc9c883);
const R0: [D; 4] = [
    D::bits(0x3f8ffffffffffffd),
    D::bits(0xbf28e6a5b61ac6e9),
    D::bits(0x3ebeb1d10c503919),
    D::bits(0xbe33d5e773d63fce),
];
const S0: [D; 4] = [
    D::bits(0x3f8ffce882c8c2a4),
    D::bits(0x3f1ea6d2dd57dbf4),
    D::bits(0x3ea13b54ce84d5a9),
    D::bits(0x3e1408bcf4745d8f),
];
const U0: [D; 7] = [
    D::bits(0xbfb2e4d699cbd01f),
    D::bits(0x3fc69d019de9e3fc),
    D::bits(0xbf8c4ce8b16cfa97),
    D::bits(0x3f36c54d20b29b6b),
    D::bits(0xbecffea773d25cad),
    D::bits(0x3e5500573b4eabd4),
    D::bits(0xbdc5e43d693fb3c8),
];
const V0: [D; 4] = [
    D::bits(0x3f8a127091c9c71a),
    D::bits(0x3f13ecbbf578c6c1),
    D::bits(0x3e91642d7ff202fd),
    D::bits(0x3dfe50183bd6d9ef),
];
const R1: [D; 4] = [
    D::bits(0xbfb0000000000000),
    D::bits(0x3f570d9f98472c61),
    D::bits(0xbef0c5c6ba169668),
    D::bits(0x3e6aaafa46ca0bd9),
];
const S1: [D; 5] = [
    D::bits(0x3f939d0b12637e53),
    D::bits(0x3f285f56b9cdf664),
    D::bits(0x3eb3bff8333f8498),
    D::bits(0x3e35ac88c97dff2c),
    D::bits(0x3dab2acfcfb97ed8),
];
const U1: [D; 5] = [
    D::bits(0xbfc91866143cbc8a),
    D::bits(0x3fa9d3c776292cd1),
    D::bits(0xbf5f55e54844f50f),
    D::bits(0x3ef8ab038fa6b88e),
    D::bits(0xbe78ac00569105b8),
];
const V1: [D; 5] = [
    D::bits(0x3f94650d3f4da9f0),
    D::bits(0x3f2a8c896c257764),
    D::bits(0x3eb6c05a894e8ca6),
    D::bits(0x3e3abf1d5ba69a86),
    D::bits(0x3db25039daca772a),
];
// Indexed by band: [2, 2.857), [2.857, 4.547), [4.547, 8), [8, inf).
const PR0: [[D; 6]; 4] = [
    [
        D::bits(0xbe77d316e927026d),
        D::bits(0xbfb1ff62495e1e42),
        D::bits(0xbff736398a24a843),
        D::bits(0xc01e8af3edafa7f3),
        D::bits(0xc02662e6c5246303),
        D::bits(0xc009de81af8fe70f),
    ],
    [
        D::bits(0xbe25e1036fe1aa86),
        D::bits(0xbfb1fff6f7c0e24b),
        D::bits(0xc00345b2aea48074),
        D::bits(0xc035f74a4cb94e14),
        D::bits(0xc04d0a22420a1a45),
        D::bits(0xc03f72aca892d80f),
    ],
    [
        D::bits(0xbda918b147e495cc),
        D::bits(0xbfb1ffffe69afbc6),
        D::bits(0xc010a370f90c6bbf),
        D::bits(0xc050eb2f5a7d1783),
        D::bits(0xc074b3b36742cc63),
        D::bits(0xc075a6ef28a38bd7),
    ],
    [
        D::bits(0x0000000000000000),
        D::bits(0xbfb1fffffffffd32),
        D::bits(0xc02029d0b44fa779),
        D::bits(0xc07011027b19e863),
        D::bits(0xc0a36a6ecd4dcafc),
        D::bits(0xc0b4850b36cc643d),
    ],
];
const PS0: [[D; 5]; 4] = [
    [
        D::bits(0x40363865908b5959),
        D::bits(0x4061069e0ee8878f),
        D::bits(0x4070e78642ea079b),
        D::bits(0x40633c033ab6faff),
        D::bits(0x402d50b344391809),
    ],
    [
        D::bits(0x4041ed9284077dd3),
        D::bits(0x40769839464a7c0e),
        D::bits(0x4092a66e6d1061d6),
        D::bits(0x40919ffcb8c39b7e),
        D::bits(0x4065b296fc379081),
    ],
    [
        D::bits(0x404e60810c98c5de),
        D::bits(0x40906d025c7e2864),
        D::bits(0x40b75af88fbe1d60),
        D::bits(0x40c2ccb8fa76fa38),
        D::bits(0x40a2cc1dc70be864),
    ],
    [
        D::bits(0x405d223307a96751),
        D::bits(0x40adf37d50596938),
        D::bits(0x40e3d2bb6eb6b05f),
        D::bits(0x40fc810f8f9fa9bd),
        D::bits(0x40e741774f2c49dc),
    ],
];
const QR0: [[D; 6]; 4] = [
    [
        D::bits(0x3e84313b54f76bdb),
        D::bits(0x3fb2bec53e883e34),
        D::bits(0x3ffff897e727779c),
        D::bits(0x402cfdbfaaf96fe5),
        D::bits(0x403faa8e29fbdc4a),
        D::bits(0x403040b171814bb4),
    ],
    [
        D::bits(0x3e32cd036adecb82),
        D::bits(0x3fb2bfee0e8d0842),
        D::bits(0x400ac0fc61149cf5),
        D::bits(0x40454f98962daedd),
        D::bits(0x406559dbe25efd1f),
        D::bits(0x4064d77c81fa21e0),
    ],
    [
        D::bits(0x3db43d8f29cc8cd9),
        D::bits(0x3fb2bfffd172b04c),
        D::bits(0x401757b0b9953dd3),
        D::bits(0x4060e3920a8788e9),
        D::bits(0x40900cf99dc8c481),
        D::bits(0x409f17e953c6e3a6),
    ],
    [
        D::bits(0x0000000000000000),
        D::bits(0x3fb2bffffffffe2c),
        D::bits(0x402789525bb334d6),
        D::bits(0x40816d6315301825),
        D::bits(0x40c14d993e18f46d),
        D::bits(0x40e212d40e901566),
    ],
];
const QS0: [[D; 6]; 4] = [
    [
        D::bits(0x403e5d96f7c07aed),
        D::bits(0x4070d591e4d14b40),
        D::bits(0x408a664522b3bf22),
        D::bits(0x408b977c9c5cc214),
        D::bits(0x406a95530e001365),
        D::bits(0xc0153e6af8b32931),
    ],
    [
        D::bits(0x40486122bfe343a6),
        D::bits(0x40862d8386544eb3),
        D::bits(0x40acf04be44dfc63),
        D::bits(0x40b93c6cd7c76a28),
        D::bits(0x40a3a8aad94fb1c0),
        D::bits(0xc062a7eb201cf40f),
    ],
    [
        D::bits(0x4054b1b3fb5e1543),
        D::bits(0x40a03ba0da21c0ce),
        D::bits(0x40d267d27b591e6d),
        D::bits(0x40ebb5e397e02372),
        D::bits(0x40e191181f7a54a0),
        D::bits(0xc0b4ea57bedbc609),
    ],
    [
        D::bits(0x406478d5365b39bc),
        D::bits(0x40bfa2584e6b0563),
        D::bits(0x4101665254d38c3f),
        D::bits(0x412883da83a52b43),
        D::bits(0x4129a66b28de0b3d),
        D::bits(0xc114fd6d2c9530c5),
    ],
];
const PR1: [[D; 6]; 4] = [
    [
        D::bits(0x3e7ce9d4f65544f4),
        D::bits(0x3fbdff42be760d83),
        D::bits(0x4002f2b7f98faec0),
        D::bits(0x40287c377f71a964),
        D::bits(0x4031b1a8177f8ee2),
        D::bits(0x40144b49a574c1fe),
    ],
    [
        D::bits(0x3e29fc21a7ad9edd),
        D::bits(0x3fbdfff55b21d17b),
        D::bits(0x400f76bce85ead8a),
        D::bits(0x40418f489da6d129),
        D::bits(0x4056c3854d2c1837),
        D::bits(0x4048478f8ea83ee5),
    ],
    [
        D::bits(0x3dad0667dae1ca7d),
        D::bits(0x3fbdffffe2c10043),
        D::bits(0x401b36046e6315e3),
        D::bits(0x405b13b9452602ed),
        D::bits(0x40802d16d052d649),
        D::bits(0x408085b8bb7e0cb7),
    ],
    [
        D::bits(0x0000000000000000),
        D::bits(0x3fbdfffffffffcce),
        D::bits(0x402a7a9d357f7fce),
        D::bits(0x4079c0d4652ea590),
        D::bits(0x40ae457da3a532cc),
        D::bits(0x40beea7ac32782dd),
    ],
];
const PS1: [[D; 5]; 4] = [
    [
        D::bits(0x40356fbd8ad5ecdc),
        D::bits(0x405f529314f92cd5),
        D::bits(0x406d08d8d5a2dbd9),
        D::bits(0x405d6b7ada1884a9),
        D::bits(0x4020bab1f44e5192),
    ],
    [
        D::bits(0x40416549a134069c),
        D::bits(0x40750c3307f1a75f),
        D::bits(0x40905b7c5037d523),
        D::bits(0x408bd67da32e31e9),
        D::bits(0x4059f26d7c2eed53),
    ],
    [
        D::bits(0x404da3eaa8af633d),
        D::bits(0x408efb361b066701),
        D::bits(0x40b4e9445706b6fb),
        D::bits(0x40bea4b0b8a5bb15),
        D::bits(0x40978030036f5e51),
    ],
    [
        D::bits(0x405c8d458e656cac),
        D::bits(0x40ac85dc964d274f),
        D::bits(0x40e20b8697c5bb7f),
        D::bits(0x40f7d42cb28f17bb),
        D::bits(0x40de1511697a0b2d),
    ],
];
const QR1: [[D; 6]; 4] = [
    [
        D::bits(0xbe87f12644c626d2),
        D::bits(0xbfba3e8e9148b010),
        D::bits(0xc006048469bb4eda),
        D::bits(0xc033a9e2c168907f),
        D::bits(0xc04529a3de104aaa),
        D::bits(0xc0355f3639cf6e52),
    ],
    [
        D::bits(0xbe35cfa9d38fc84f),
        D::bits(0xbfba3feb51aeed54),
        D::bits(0xc01270c23302d9ff),
        D::bits(0xc04cec71c25d16da),
        D::bits(0xc06c87d34718d55f),
        D::bits(0xc06b66b95f5c1bf6),
    ],
    [
        D::bits(0xbdb6fa431aa1a098),
        D::bits(0xbfba3fffcb597fef),
        D::bits(0xc0201ce6ca03ad4b),
        D::bits(0xc066f56d6ca7b9b0),
        D::bits(0xc09574c66931734f),
        D::bits(0xc0a468e388fda79d),
    ],
    [
        D::bits(0x0000000000000000),
        D::bits(0xbfba3ffffffffdf3),
        D::bits(0xc0304591a26779f7),
        D::bits(0xc087bcd053e4b576),
        D::bits(0xc0c724e740f87415),
        D::bits(0xc0e7a6d065d09c6a),
    ],
];
const QS1: [[D; 6]; 4] = [
    [
        D::bits(0x403d888a78ae64ff),
        D::bits(0x406f9f68db821cba),
        D::bits(0x4087ac05ce49a0f7),
        D::bits(0x40871b2548d4c029),
        D::bits(0x40637e5e3c3ed8d4),
        D::bits(0xc013d686e71be86b),
    ],
    [
        D::bits(0x4047d523ccd367e4),
        D::bits(0x40850eebc031ee3e),
        D::bits(0x40aa684e448e7c9a),
        D::bits(0x40b5abbaa61d54a6),
        D::bits(0x409dbc7a0dd4df4b),
        D::bits(0xc060e670290a311f),
    ],
    [
        D::bits(0x405451b2ff5a11b2),
        D::bits(0x409f1f31e77bf839),
        D::bits(0x40d10f1f0d64ce29),
        D::bits(0x40e8576daabad197),
        D::bits(0x40db4b04cf7c364b),
        D::bits(0xc0b26f2efcffa004),
    ],
    [
        D::bits(0x40642ca6de5bcde5),
        D::bits(0x40be9162d0d88419),
        D::bits(0x4100579ab0b75e98),
        D::bits(0x4125f65372869c19),
        D::bits(0x412457d27719ad5c),
        D::bits(0xc111f9690ea5aa18),
    ],
];

#[inline(always)]
fn high(x: D) -> u32 {
    (x.0.to_bits() >> 32) as u32
}
/// `c[0] + z*(c[1] + z*(...))`, innermost term last.
#[inline(always)]
fn poly<const N: usize>(z: D, c: &[D; N]) -> D {
    let mut r = c[N - 1];
    let mut i = N - 1;
    while i > 0 {
        i -= 1;
        r = c[i] + z * r;
    }
    r
}
const ONE: D = D(1.0);

#[inline(always)]
fn ratio<const N: usize>(z: D, k: usize, r: &[[D; 6]; 4], s: &[[D; N]; 4]) -> D {
    poly(z, &r[k]) / (ONE + z * poly(z, &s[k]))
}

#[inline(always)]
fn correction<const ORDER_ONE: bool>(x: D, cc: D, ss: D) -> D {
    let (pr, ps, qr, qs, bias) = if ORDER_ONE {
        (&PR1, &PS1, &QR1, &QS1, D(0.375))
    } else {
        (&PR0, &PS0, &QR0, &QS0, D(-0.125))
    };
    let k = (band(high(x)) & 3) as usize;
    let z = ONE / (x * x);
    let lead = (ONE + ratio(z, k, pr, ps)) * cc;
    // The correction band keeps both operations finite and normal.
    // Repeat them when inexact can trap; otherwise its flag is sticky.
    let z = if fpcr() & (1 << 12) != 0 { ONE / (x * x) } else { z };
    lead - ((bias + ratio(z, k, qr, qs)) / x) * ss
}

// Phase combination for |x| >= 2. The cosine identity avoids cancellation in
// whichever of sin(x) +- cos(x) is small; huge x would overflow 2*x.
fn common0(ix: u32, x: D, y0: bool) -> D {
    let s = sin(x);
    let mut c = cos(x);
    if y0 {
        c = -c;
    }
    let mut cc = s + c;
    if ix < 0x7fe00000 {
        let mut ss = s - c;
        let z = -cos(D(2.0) * x);
        if (s * c).0 < 0.0 {
            cc = z / ss;
        } else {
            ss = z / cc;
        }
        if ix < 0x48000000 {
            if y0 {
                ss = -ss;
            }
            cc = correction::<false>(x, cc, ss);
        }
    }
    INVSQRTPI * cc / sqrt(x)
}

fn common1(ix: u32, x: D, y1: bool, negative: bool) -> D {
    let mut s = sin(x);
    if y1 {
        s = -s;
    }
    let c = cos(x);
    let mut cc = s - c;
    if ix < 0x7fe00000 {
        let mut ss = -s - c;
        let z = cos(D(2.0) * x);
        if (s * c).0 > 0.0 {
            cc = z / ss;
        } else {
            ss = z / cc;
        }
        if ix < 0x48000000 {
            if y1 {
                ss = -ss;
            }
            cc = correction::<true>(x, cc, ss);
        }
    }
    if negative {
        cc = -cc;
    }
    INVSQRTPI * cc / sqrt(x)
}

fn kernel_j0(x: D) -> D {
    let ix = high(x) & 0x7fffffff;
    if ix >= 0x7ff00000 {
        return ONE / (x * x);
    }
    let mut x = x.abs();
    if ix >= 0x40000000 {
        return common0(ix, x, false);
    }
    if ix >= 0x3f200000 {
        let z = x * x;
        let r = z * poly(z, &R0);
        let s = ONE + z * poly(z, &S0);
        let half = x / D(2.0);
        return (ONE + half) * (ONE - half) + z * (r / s);
    }
    if ix >= 0x38000000 {
        x = D(0.25) * x * x;
    }
    ONE - x
}

fn kernel_j1(x: D) -> D {
    let ix = high(x);
    let negative = ix >> 31 != 0;
    let ix = ix & 0x7fffffff;
    if ix >= 0x7ff00000 {
        return ONE / (x * x);
    }
    if ix >= 0x40000000 {
        return common1(ix, x.abs(), false, negative);
    }
    let z = if ix >= 0x38000000 {
        let z = x * x;
        z * poly(z, &R1) / (ONE + z * poly(z, &S1))
    } else {
        x
    };
    (D(0.5) + z) * x
}

// Shared domain handling of y0 and y1.
#[inline(always)]
fn y_special(x: D) -> Option<D> {
    let w = hold(x.0.to_bits());
    if w << 1 == 0 {
        Some(D(-1.0) / D(0.0))
    } else if w >> 63 != 0 {
        Some(D(0.0) / D(0.0))
    } else if high(x) >= 0x7ff00000 {
        Some(ONE / x)
    } else {
        None
    }
}

fn kernel_y0(x: D) -> D {
    if let Some(r) = y_special(x) {
        return r;
    }
    let ix = high(x);
    if ix >= 0x40000000 {
        return common0(ix, x, true);
    }
    if ix >= 0x3e400000 {
        let z = x * x;
        let u = poly(z, &U0);
        let v = ONE + z * poly(z, &V0);
        return u / v + TPI * (kernel_j0(x) * log(x));
    }
    U0[0] + TPI * log(x)
}

fn kernel_y1(x: D) -> D {
    if let Some(r) = y_special(x) {
        return r;
    }
    let ix = high(x);
    if ix >= 0x40000000 {
        return common1(ix, x, true, false);
    }
    if ix < 0x3c900000 {
        return -TPI / x;
    }
    let z = x * x;
    let u = poly(z, &U1);
    let v = ONE + z * poly(z, &V1);
    x * (u / v) + TPI * (kernel_j1(x) * log(x) - ONE / x)
}

#[unsafe(no_mangle)]
pub extern "C" fn j0(x: f64) -> f64 {
    kernel_j0(D(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn j1(x: f64) -> f64 {
    kernel_j1(D(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn y0(x: f64) -> f64 {
    kernel_y0(D(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn y1(x: f64) -> f64 {
    kernel_y1(D(x)).0
}
