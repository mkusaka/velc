//! The generators against musl 1.2.6, including the rand48 saved buffer and
//! reseeded serial draws of rand. Verus proves the multiplications; the stubs
//! here give arbitrary results and record their inputs.
use super::*;
use velc_os::rng::state48;

// musl 1.2.6 src/prng/__seed48.c, in low-word-first order.
const INITIAL48: [u16; 7] = [0, 0, 0, 0xe66d, 0xdeec, 5, 11];

static mut ASKED: (u64, u64, u16) = (0, 0, 0);
static mut ANSWER: u64 = 0;
fn next(s: u64) -> u64 {
    unsafe {
        ASKED.0 = s;
        ANSWER = kani::any();
        ANSWER
    }
}
fn next_r(s: u32) -> u32 {
    next(s.into()) as u32
}
fn next48(x: u64, a: u64, c: u16) -> u64 {
    unsafe {
        ASKED = (x, a, c);
        ANSWER = kani::any();
        kani::assume(ANSWER < 1 << 48);
        ANSWER
    }
}
static mut ROUND_DOWN: bool = false;
/// At `fsub` or `subsd`, exact cancellation is negative zero in round-down.
fn difference(a: f64, b: f64) -> f64 {
    let r = a - b;
    if r == 0.0 && unsafe { ROUND_DOWN } {
        return -0.0;
    }
    r
}
fn number(w: [u16; 3]) -> u64 {
    u64::from(w[0]) | u64::from(w[1]) << 16 | u64::from(w[2]) << 32
}
fn state() -> [u16; 3] {
    let words = unsafe { *state48() };
    [words[0], words[1], words[2]]
}

#[kani::proof]
#[kani::unwind(8)]
fn seeds() {
    let (first, second): ([u16; 3], [u16; 3]) = (kani::any(), kani::any());
    let (prior, all): ([u16; 7], [u16; 7]) = (kani::any(), kani::any());
    let seed: i64 = kani::any();
    let same = |a: [u16; 3], b: [u16; 3]| assert!(number(a) == number(b));
    let at: usize = kani::any();
    kani::assume(at < 7);
    let parameters = || assert!(at < 3 || unsafe { (*state48())[at] == all[at] });
    unsafe {
        if kani::any() {
            let old = seed48(first.as_ptr()).cast::<[u16; 3]>();
            kani::assert(
                number(*old) == number([INITIAL48[0], INITIAL48[1], INITIAL48[2]])
                    && (at < 3 || (*state48())[at] == INITIAL48[at]),
                "first seed48 uses musl's initial image",
            );
            same(state(), first);
            return;
        }
        lcong48(prior.as_ptr());
        let old = seed48(first.as_ptr()).cast::<[u16; 3]>();
        lcong48(all.as_ptr());
        assert!((*state48())[at] == all[at]);
        same(*old, [prior[0], prior[1], prior[2]]);
        assert!(seed48(first.as_ptr()) == old.cast());
        same(*old, [all[0], all[1], all[2]]);
        same(state(), first);
        parameters();
        assert!(seed48(second.as_ptr()) == old.cast());
        same(*old, first);
        same(state(), second);
        parameters();
        // musl copies the live seed to the saved buffer before reading s.
        assert!(seed48(old.cast()) == old.cast());
        same(*old, second);
        same(state(), second);
        parameters();
        assert!(seed48(first.as_ptr()) == old.cast());
        // The old buffer holds second, independently of the current seed first.
        srand48(seed);
        same(state(), [0x330e, seed as u16, (seed >> 16) as u16]);
        kani::assert(
            number(*old) == number(first),
            "srand48 saves the preceding seed",
        );
        parameters();
    }
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(velc_os::rng::advance48, next48)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::fp::sub64, difference)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(velc_os::rng::sub64, difference))]
fn numbers48() {
    let mut own: [u16; 3] = kani::any();
    let first: bool = kani::any();
    let all: [u16; 7] = if first { INITIAL48 } else { kani::any() };
    let before = own;
    let global: bool = kani::any();
    let saved_input = !first && !global && kani::any();
    let saved: [u16; 3] = kani::any();
    unsafe {
        let previous = if first {
            None
        } else {
            seed48(saved.as_ptr());
            let previous = seed48(saved.as_ptr()).cast::<[u16; 3]>();
            lcong48(all.as_ptr());
            Some(previous)
        };
        let p = match previous {
            Some(previous) if saved_input => previous.cast(),
            _ => own.as_mut_ptr(),
        };
        ROUND_DOWN = kani::any();
        let float = |r: f64| {
            // musl src/prng/drand48.c forms 1.x from the 48-bit word and subtracts one.
            if ANSWER == 0 && ROUND_DOWN {
                return r.to_bits() == (-0.0f64).to_bits();
            }
            r.to_bits() == (f64::from_bits(0x3ff << 52 | ANSWER << 4) - 1.0).to_bits()
        };
        kani::assert(
            match (kani::any::<u8>() % 3, global) {
                (0, false) => nrand48(p) == (ANSWER >> 17) as i64,
                (0, true) => lrand48() == (ANSWER >> 17) as i64,
                (1, false) => jrand48(p) == i64::from((ANSWER >> 16) as i32),
                (1, true) => mrand48() == i64::from((ANSWER >> 16) as i32),
                (_, false) => float(erand48(p)),
                (_, true) => float(drand48()),
            },
            "rand48 projects the advanced state",
        );
        let start = [all[0], all[1], all[2]];
        let input = if global {
            start
        } else if saved_input {
            saved
        } else {
            before
        };
        let asked = ASKED.0 == number(input)
            && ASKED.1 == number([all[3], all[4], all[5]])
            && ASKED.2 == all[6];
        if first {
            kani::assert(asked, "first rand48 draw uses musl's initial image");
        } else {
            assert!(asked);
        }
        assert!(
            number(own)
                == if global || saved_input {
                    number(before)
                } else {
                    ANSWER
                }
        );
        if let Some(previous) = previous {
            assert!(number(*previous) == if saved_input { ANSWER } else { number(saved) });
        }
        assert!(number(state()) == if global { ANSWER } else { number(start) });
        let at: usize = kani::any();
        kani::assume((3..7).contains(&at));
        assert!((*state48())[at] == all[at]);
    }
}

#[kani::proof]
#[kani::unwind(3)]
#[kani::stub(velc_os::rng::advance, next)]
#[kani::stub(velc_os::rng::advance_r, next_r)]
fn numbers() {
    let seed: u32 = kani::any();
    let mut own = seed;
    unsafe {
        let r = rand_r(&mut own);
        let mut x = ANSWER as u32;
        assert!(ASKED.0 == seed.into() && own == x);
        x ^= x >> 11;
        x ^= x << 7 & 0x9d2c_5680;
        x ^= x << 15 & 0xefc6_0000;
        x ^= x >> 18;
        assert!(r == (x / 2) as i32);
        srand(seed);
        assert!(rand() == (ANSWER >> 33) as i32 && ASKED.0 == u64::from(seed.wrapping_sub(1)));
        let state = ANSWER;
        // Also check the handoff to the first threaded draw.
        if kani::any() {
            assert!(velc_lock::threads::MODE.begin_threads());
        }
        assert!(rand() == (ANSWER >> 33) as i32 && ASKED.0 == state);
        // On either path the draw before has stored its state.
        let state = ANSWER;
        kani::assert(
            rand() == (ANSWER >> 33) as i32 && ASKED.0 == state,
            "rand stores the preceding draw",
        );
    }
}
