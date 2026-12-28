//! AAPCS64 variadic cursor. C passes this 32-byte record by reference to a
//! copy, so callee signatures take a pointer exactly as on x86_64.
use vstd::prelude::*;

verus! {

/// Advance one register-save offset. Offsets are negative while the save area
/// still holds arguments; the first nonnegative result selects the stack.
/// Returns the register displacement, if any, and the stored successor.
pub fn register_step(offset: i32, size: i32) -> (r: (Option<i32>, i32))
    requires size == 8 || size == 16,
    ensures
        offset >= 0 ==> r.0.is_none() && r.1 == offset,
        offset < 0 ==> r.1 == offset + size,
        r.0.is_some() <==> offset < 0 && offset + size <= 0,
        r.0.is_some() ==> r.0.unwrap() == offset,
{
    if offset >= 0 {
        return (None, offset);
    }
    let next = offset + size;
    (if next <= 0 { Some(offset) } else { None }, next)
}

/// Padding that aligns a stacked quadword argument.
pub fn quad_padding(low: u8) -> (r: usize)
    requires low < 16,
    ensures r < 16, (low as int + r as int) % 16 == 0,
{
    if low == 0 { 0 } else { 16 - low as usize }
}

}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct VaList {
    stack: *const u8,
    gr_top: *const u8,
    vr_top: *const u8,
    gr_offs: i32,
    vr_offs: i32,
}
const _: () = {
    assert!(core::mem::size_of::<VaList>() == 32);
    assert!(core::mem::align_of::<VaList>() == 8);
    assert!(core::mem::offset_of!(VaList, gr_offs) == 24);
    assert!(core::mem::offset_of!(VaList, vr_offs) == 28);
};

#[allow(dead_code)]
impl VaList {
    /// Storage of the next integer or pointer argument.
    ///
    /// # Safety
    /// The record describes live variadic storage holding such an argument.
    pub unsafe fn general(&mut self) -> *const u8 {
        let (at, next) = register_step(self.gr_offs, 8);
        self.gr_offs = next;
        match at {
            // SAFETY: a negative checked displacement stays in the save area.
            Some(at) => unsafe { self.gr_top.offset(at as isize) },
            None => {
                let p = self.stack;
                // SAFETY: the caller guarantees one more stacked argument.
                self.stack = unsafe { p.add(8) };
                p
            }
        }
    }
    /// Storage of the next double.
    ///
    /// # Safety
    /// As for `general`, with a floating argument.
    pub unsafe fn double(&mut self) -> *const u8 {
        let (at, next) = register_step(self.vr_offs, 16);
        self.vr_offs = next;
        match at {
            // SAFETY: a negative checked displacement stays in the save area.
            Some(at) => unsafe { self.vr_top.offset(at as isize) },
            None => {
                let p = self.stack;
                // SAFETY: the caller guarantees one more stacked argument.
                self.stack = unsafe { p.add(8) };
                p
            }
        }
    }
    /// Storage of the next binary128 long double; stacked ones are aligned.
    ///
    /// # Safety
    /// As for `general`, with a long double argument.
    pub unsafe fn quad(&mut self) -> *const u8 {
        let (at, next) = register_step(self.vr_offs, 16);
        self.vr_offs = next;
        match at {
            // SAFETY: a negative checked displacement stays in the save area.
            Some(at) => unsafe { self.vr_top.offset(at as isize) },
            None => {
                let pad = quad_padding((self.stack.addr() & 15) as u8);
                // SAFETY: the caller guarantees an aligned stacked quadword.
                unsafe {
                    let p = self.stack.add(pad);
                    self.stack = p.add(16);
                    p
                }
            }
        }
    }
}
