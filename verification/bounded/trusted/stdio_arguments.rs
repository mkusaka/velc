use super::*;

static mut ERRNO: i32 = 0;

unsafe extern "C" fn slot() -> *mut i32 {
    &raw mut ERRNO
}

unsafe extern "C" fn message_for(e: i32) -> *const u8 {
    if e < 0 { b"negative\0".as_ptr() } else { b"nonnegative\0".as_ptr() }
}

#[kani::proof]
#[kani::stub(__errno_location, slot)]
#[kani::stub(strerror, message_for)]
fn check_error_text() {
    unsafe { ERRNO = kani::any() };
    let r = error_text();
    ensures!(error_text);
}

#[cfg(target_arch = "aarch64")]
const GP: usize = 8;
#[cfg(target_arch = "x86_64")]
const GP: usize = 6;
const FP: usize = 8;

#[repr(C, align(16))]
struct Save<T> {
    gp: [T; GP],
    fp: [[u64; 2]; FP],
}

#[repr(align(16))]
struct Stack<T>([T; 4]);

#[cfg(target_arch = "aarch64")]
#[repr(C)]
#[derive(PartialEq)]
struct Fields(*const u8, *const u8, *const u8, i32, i32);

#[cfg(target_arch = "x86_64")]
#[repr(C)]
#[derive(PartialEq)]
struct Fields(u32, u32, *const u8, *const u8);

fn cursor<T>(save: &Save<T>, g: usize, f: usize, stack: *const u8) -> Fields {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        Fields(stack, save.gp.as_ptr().add(GP).cast(), save.fp.as_ptr().add(FP).cast(),
            (g as i32 - GP as i32) * 8, (f as i32 - FP as i32) * 16)
    }
    #[cfg(target_arch = "x86_64")]
    Fields((8 * g) as u32, (48 + 16 * f) as u32, stack, core::ptr::from_ref(save).cast())
}

fn fields(args: &Args) -> Fields {
    unsafe { core::mem::transmute(args.0) }
}

fn list(fields: Fields) -> Args {
    Args(unsafe { core::mem::transmute(fields) })
}

macro_rules! gp_case {
    ($save:expr, $stack:expr) => {{
        let save = $save;
        let stack = $stack;
        let g = kani::any_where(|i: &usize| *i <= GP);
        let f = kani::any_where(|i: &usize| *i <= FP);
        let shift = usize::from(kani::any::<bool>());
        let start = unsafe { stack.0.as_ptr().add(shift) };
        let args = list(cursor(save, g, f, start.cast()));
        let (expected, next, sp) = if g == GP {
            (stack.0[shift], g, unsafe { start.add(1) })
        } else {
            (save.gp[g], g + 1, start)
        };
        (args, expected, cursor(save, next, f, sp.cast()))
    }};
}

#[kani::proof]
fn check_int() {
    let save = Save { gp: kani::any::<[u64; GP]>(), fp: [[0; 2]; FP] };
    let stack = Stack(kani::any());
    let (mut args, expected, after) = gp_case!(&save, &stack);
    let r = unsafe { args.int() };
    ensures!(int);
}

#[kani::proof]
fn check_word() {
    let save = Save { gp: kani::any::<[u64; GP]>(), fp: [[0; 2]; FP] };
    let stack = Stack(kani::any());
    let (mut args, expected, after) = gp_case!(&save, &stack);
    let r = unsafe { args.word() };
    ensures!(word);
}

#[kani::proof]
fn check_pointer() {
    let data = [0u8; 2];
    let a = if kani::any() { data.as_ptr() } else { core::ptr::null() };
    let b = if kani::any() { unsafe { data.as_ptr().add(1) } } else { core::ptr::null() };
    let save = Save { gp: [a; GP], fp: [[0; 2]; FP] };
    let stack = Stack([b; 4]);
    let (mut args, expected, after) = gp_case!(&save, &stack);
    let r = unsafe { args.pointer() };
    ensures!(pointer);
}

#[kani::proof]
fn check_double_bits() {
    let save = Save { gp: [0u64; GP], fp: kani::any() };
    let stack = Stack(kani::any::<[u64; 4]>());
    let g = kani::any_where(|i: &usize| *i <= GP);
    let f = kani::any_where(|i: &usize| *i <= FP);
    let shift = usize::from(kani::any::<bool>());
    let start = unsafe { stack.0.as_ptr().add(shift) };
    let mut args = list(cursor(&save, g, f, start.cast()));
    let (expected, next, sp) = if f == FP {
        (stack.0[shift], f, unsafe { start.add(1) })
    } else {
        (save.fp[f][0], f + 1, start)
    };
    let after = cursor(&save, g, next, sp.cast());
    let r = unsafe { args.double_bits() };
    ensures!(double_bits);
}

#[kani::proof]
fn check_long_double_bits() {
    let save = Save { gp: [0u64; GP], fp: kani::any() };
    let stack = Stack(kani::any::<[u64; 4]>());
    let g = kani::any_where(|i: &usize| *i <= GP);
    let f = kani::any_where(|i: &usize| *i <= FP);
    let shift = usize::from(kani::any::<bool>());
    let start = unsafe { stack.0.as_ptr().add(shift) };
    let mut args = list(cursor(&save, g, f, start.cast()));
    let (words, next, sp) = if cfg!(target_arch = "x86_64") || f == FP {
        let at = 2 * shift;
        ([stack.0[at], stack.0[at + 1]], f, unsafe { stack.0.as_ptr().add(at + 2) })
    } else {
        (save.fp[f], f + 1, start)
    };
    let after = cursor(&save, g, next, sp.cast());
    #[cfg(target_arch = "x86_64")]
    let expected = (words[0], words[1] as u16);
    #[cfg(target_arch = "aarch64")]
    let expected = {
        let head = (words[1] >> 48) as u16;
        let explicit = u128::from((1..0x7fff).contains(&(head & 0x7fff)));
        ((explicit << 112) | (((words[1] & 0xffff_ffff_ffff) as u128) << 64) | words[0] as u128, head)
    };
    let r = unsafe { args.long_double_bits() };
    ensures!(long_double_bits);
}

#[kani::proof]
fn check_again() {
    let save = Save { gp: [0u64; GP], fp: [[0; 2]; FP] };
    let stack = Stack([0u64; 4]);
    let (args, _, _) = gp_case!(&save, &stack);
    let before = fields(&args);
    let copy = args.again();
    ensures!(again);
}
