//! hooks: scan crates/velc-scan/src/lib.rs
use super::*;
use crate::pbt::*;
use crate::scanner::item::Source;

unsafe extern "C" {
    fn fmemopen(at: *mut u8, n: usize, mode: *const u8) -> *mut c_void;
    fn fclose(f: *mut c_void) -> i32;
}

check!(scan_errno, 5000, |d| {
    let e = d.number() as i32;
    super::errno(e);
    ensure!(errno_now() == e);
});

// Some pointers in the saved registers and the others on the stack, as a variadic call leaves them.
check!(scan_arguments, 10000, |d| {
    let saved = d.size(0, if cfg!(target_arch = "aarch64") { 8 } else { 6 });
    let n = d.size(1, 12);
    let value = |i: usize| core::ptr::without_provenance_mut::<u8>(0x1000 + i);
    let registers = d.place(0, 8 * saved, 8).cast::<*mut u8>();
    let rest = n.saturating_sub(saved);
    let stack = d.place(1, 8 * rest, 8).cast::<*mut u8>();
    for i in 0..saved {
        registers.add(i).write(value(i));
    }
    for i in 0..rest {
        stack.add(i).write(value(saved + i));
    }
    #[cfg(target_arch = "aarch64")]
    let list: VaList = core::mem::transmute([
        stack.addr(),
        registers.addr() + 8 * saved,
        0,
        -(8 * saved as i32) as u32 as usize,
    ]);
    #[cfg(target_arch = "x86_64")]
    let list = VaList {
        gp: 48 - 8 * saved as u32,
        fp: 176,
        overflow: stack.cast(),
        saved: registers.cast::<usize>().wrapping_sub(6 - saved),
    };
    let mut args = Args(list);
    let k = d.size(0, n);
    for i in 0..k {
        ensure!(args.next() == value(i));
    }
    // A copy goes on from here on its own.
    let mut copy = args.again();
    for _ in 0..2 {
        for i in k..n {
            ensure!(copy.next() == value(i));
        }
        core::mem::swap(&mut copy, &mut args);
    }
});

check!(scan_stream, 3000, |d| {
    d.fill(0);
    let n = d.size(1, 50);
    let p = d.place(0, n, 1);
    let mut expected = [0u8; 50];
    expected[..n].copy_from_slice(core::slice::from_raw_parts(p, n));
    let f = fmemopen(p, n, c"r".as_ptr().cast());
    ensure!(!f.is_null());
    let mut s = Reader::hold(f).unwrap();
    ensure!(s.bytes.is_empty());
    let mut i = 0;
    for _ in 0..d.size(1, 60) {
        let got = s.read();
        ensure!(got == if i < n { expected[i] as i32 } else { -1 });
        if i < n {
            if d.bool() {
                s.back(got as u8);
            } else {
                i += 1;
                if i == n {
                    ensure!(s.used > 0 && s.used == s.bytes.len());
                    s.refill();
                    ensure!(s.used == 0);
                    ensure!(s.bytes.is_empty());
                }
            }
        }
    }
    drop(s);
    let mut rest = Reader::hold(f).unwrap();
    ensure!(rest.read() == if i < n { expected[i] as i32 } else { -1 });
    drop(rest);
    fclose(f);
});
