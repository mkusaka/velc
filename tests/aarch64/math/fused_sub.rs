#[allow(dead_code)]
#[path = "fp.rs"]
mod fp;

fn reference(x: f64, y: f64, z: f64) -> f64 {
    let negated;
    // SAFETY: FNEG works on registers and uses the current architectural NaN mode.
    unsafe {
        core::arch::asm!("fneg {out:d}, {z:d}", out = lateout(vreg) negated,
            z = in(vreg) z, options(nomem, nostack));
    }
    fp::fma64(x, y, negated)
}

fn observed(f: fn(f64, f64, f64) -> f64, x: f64, y: f64, z: f64) -> (u64, u64) {
    fp::set_fpsr(0);
    let result = f(x, y, z).to_bits();
    (result, fp::fpsr() & 0x9f)
}

fn main() {
    let saved_control = fp::fpcr();
    let saved_status = fp::fpsr();
    let quiet = f64::from_bits(0xfff8_0000_0000_1234);
    let signal = f64::from_bits(0x7ff0_0000_0000_4321);
    let check = |x, y, z| {
        let (x, y, z) = std::hint::black_box((x, y, z));
        assert_eq!(
            observed(fp::fnmsub64, x, y, z),
            observed(reference, x, y, z),
            "FNMSUB scalar result or flags"
        );
    };
    for mode in 0..8 {
        fp::set_fpcr(
            (saved_control & !((3 << 22) | (1 << 25))) | ((mode & 3) << 22) | ((mode >> 2) << 25),
        );
        check(3.0, 2.0, 4.0);
        check(-0.0, 1.0, 0.0);
        check(1.0, 2.0, quiet);
        check(quiet, 1.0, signal);
        check(1.0, signal, quiet);
        let mut random = 0x6c6f_6732_6670_6d61u64;
        let ih = f64::from_bits(0x3ff7_1547_6520_0000);
        for i in 0..4096u64 {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let r = f64::from_bits(
                ((i & 1) << 63) | ((1009 + i % 7) << 52) | (random & 0x000f_ffff_ffff_ffff),
            );
            check(r, ih, fp::mul64(r, ih));
        }
    }
    fp::set_fpcr(saved_control);
    fp::set_fpsr(saved_status);
    println!("FNMSUB matches FNEG + FMADD in four rounding modes with and without default NaNs");
}
