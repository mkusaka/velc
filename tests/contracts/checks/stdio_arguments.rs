//! hooks: stdio crates/velc-stdio/src/arguments.rs
use super::*;
use crate::pbt::*;

/// Where the next arguments of a call are, written after the ABI and not after the source.
struct Call {
    general: *mut u8,
    vector: *mut u8,
    stack: *mut u8,
    g: usize,
    v: usize,
}
#[cfg(target_arch = "aarch64")]
const GENERAL: usize = 8;
#[cfg(target_arch = "x86_64")]
const GENERAL: usize = 6;
impl Call {
    unsafe fn on_stack(&mut self, n: usize) -> *mut u8 {
        unsafe {
            let at = self.stack.add(self.stack.align_offset(n));
            self.stack = at.add(n);
            at
        }
    }
    unsafe fn general(&mut self) -> *mut u8 {
        if self.g == GENERAL {
            return unsafe { self.on_stack(8) };
        }
        self.g += 1;
        unsafe { self.general.add(8 * self.g - 8) }
    }
    unsafe fn vector(&mut self, n: usize) -> *mut u8 {
        // x86-64 has no register for a long double.
        if self.v == 8 || cfg!(target_arch = "x86_64") && n == 16 {
            return unsafe { self.on_stack(n) };
        }
        self.v += 1;
        unsafe { self.vector.add(16 * self.v - 16) }
    }
    /// As va_start leaves it.
    unsafe fn list(&self) -> Args {
        #[cfg(target_arch = "aarch64")]
        let words = [
            self.stack as u64,
            self.general as u64 + 64,
            self.vector as u64 + 128,
            (8 * self.g as u64).wrapping_sub(64) & 0xffff_ffff | (16 * self.v as u64).wrapping_sub(128) << 32,
        ];
        #[cfg(target_arch = "x86_64")]
        let words = [(8 * self.g + ((48 + 16 * self.v) << 32)) as u64, self.stack as u64, self.general as u64];
        Args(unsafe { core::mem::transmute(words) })
    }
}

check!(argument_list, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let count = d.size(0, 24);
    // The save area, and the stack with 8 or 16 bytes of named arguments before it.
    let save = d.place(0, 8 * GENERAL + 128, 16);
    let mut call = Call {
        general: save,
        vector: save.add(8 * GENERAL),
        stack: d.place(1, 16 * count + 24, 16).add(d.pick(&[0, 8])),
        g: d.size(0, GENERAL),
        v: d.size(0, 8),
    };
    let mut args = call.list();
    let mut all = [(0u8, 0u64, 0u64); 24];
    for one in &mut all[..count] {
        *one = (d.raw() as u8 % 5, d.number(), d.number());
        match one.0 {
            0..3 => call.general().cast::<u64>().write(one.1),
            3 => call.vector(8).cast::<u64>().write(one.1),
            _ => call.vector(16).cast::<[u64; 2]>().write([one.1, one.2]),
        }
    }
    d.remember();
    for &(kind, x, y) in &all[..count] {
        // A copy takes the same argument, which stays the next one.
        for mut list in [args.again(), args.again()] {
            ensure!(match kind {
                0 => list.int() == Ok(x as i32),
                1 => list.word() == Ok(x),
                2 => list.pointer() == Ok(x as usize as *const u8),
                3 => list.double_bits() == Ok(x),
                #[cfg(target_arch = "x86_64")]
                _ => list.long_double_bits() == (x, y as u16),
                #[cfg(target_arch = "aarch64")]
                _ => list.long_double_bits() == crate::float128::unpack(u128::from(x) | u128::from(y) << 64),
            });
        }
        let _ = match kind {
            0 => args.int().map(|_| ()),
            1 => args.word().map(|_| ()),
            2 => args.pointer().map(|_| ()),
            3 => args.double_bits().map(|_| ()),
            _ => {
                args.long_double_bits();
                Ok(())
            }
        };
    }
    ensure!(d.kept(save, 0));
});

check!(argument_error_text, 5000, |d| {
    let e = if d.bool() { d.size(0, 140) as i32 } else { d.number() as i32 };
    put_errno(e);
    let text = core::ffi::CStr::from_ptr(error_text().cast()).to_bytes();
    ensure!(!text.is_empty() && text.len() < 100 && errno_now() == e);
    ensure!((e == 2) == (text == b"No such file or directory") && (e == 22) == (text == b"Invalid argument"));
});
