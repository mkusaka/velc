//! The attributes of `posix_spawn` against the layout and the statements of
//! musl 1.2.6, for all contents of an object and all arguments.
use super::*;

/// flags, pgroup, the two signal sets, priority and policy, function, reserved.
#[repr(align(8))]
struct Object([u32; 84]);
const DEFAULTS: usize = 2;
const MASK: usize = 34;

#[kani::proof]
#[kani::unwind(86)]
fn attributes() {
    assert!(core::mem::size_of::<Attr>() == 336 && core::mem::align_of::<Attr>() == 8);
    let mut o = Object(kani::any());
    let old = o.0;
    let mut want = old;
    let a: *mut Attr = o.0.as_mut_ptr().cast();
    let (set, group): ([u32; 32], i32) = (kani::any(), kani::any());
    #[repr(align(8))]
    struct Signals([u32; 32]);
    let input = Signals(set);
    let mut output = Signals(kani::any());
    let original_number: i32 = kani::any();
    let mut number = original_number;
    let at: usize = kani::any();
    kani::assume(at < 32);
    unsafe {
        match kani::any::<u8>() {
            0 => {
                assert!(posix_spawnattr_init(a, Tracked::assume_new()) == 0);
                want = [0; 84];
            }
            1 => {
                let flags: i16 = kani::any();
                // All flags of <spawn.h>: 1, 2, 4, 8, 16, 32, 64 and 128.
                let r = posix_spawnattr_setflags(&mut *a, flags);
                assert!(r == if flags as u32 & !0xff != 0 { 22 } else { 0 });
                if r == 0 {
                    want[0] = flags as u32;
                }
            }
            2 => {
                let mut flags: i16 = kani::any();
                assert!(
                    posix_spawnattr_getflags(&*a, &mut flags, Tracked::assume_new()) == 0
                        && flags == old[0] as i16
                );
            }
            3 => {
                assert!(posix_spawnattr_setpgroup(&mut *a, group) == 0);
                want[1] = group as u32;
            }
            4 => assert!(
                posix_spawnattr_getpgroup(&*a, &mut number, Tracked::assume_new()) == 0
                    && number as u32 == old[1]
            ),
            5 => {
                assert!(posix_spawnattr_setsigdefault(&mut *a, &*input.0.as_ptr().cast()) == 0);
                want[DEFAULTS..DEFAULTS + 32].copy_from_slice(&set);
            }
            6 => {
                assert!(posix_spawnattr_setsigmask(&mut *a, &*input.0.as_ptr().cast()) == 0);
                want[MASK..MASK + 32].copy_from_slice(&set);
            }
            7 => {
                assert!(
                    posix_spawnattr_getsigdefault(
                        &*a,
                        output.0.as_mut_ptr().cast(),
                        Tracked::assume_new()
                    ) == 0
                );
                assert!(output.0[at] == old[DEFAULTS + at]);
            }
            8 => {
                assert!(
                    posix_spawnattr_getsigmask(
                        &*a,
                        output.0.as_mut_ptr().cast(),
                        Tracked::assume_new()
                    ) == 0
                );
                assert!(output.0[at] == old[MASK + at]);
            }
            9 => {
                // As after sigemptyset and sigaddset, only the low word has a value.
                let partial = Sigset {
                    low: kani::any(),
                    tail: [MaybeUninit::uninit(); 15],
                };
                let mut attr = MaybeUninit::<Attr>::uninit();
                assert!(posix_spawnattr_init(attr.as_mut_ptr(), Tracked::assume_new()) == 0);
                let attr = attr.assume_init_mut();
                let mut out = MaybeUninit::<Sigset>::uninit();
                let slot = Tracked::assume_new();
                if kani::any() {
                    assert!(posix_spawnattr_setsigdefault(attr, &partial) == 0);
                    assert!(posix_spawnattr_getsigdefault(attr, out.as_mut_ptr(), slot) == 0);
                } else {
                    assert!(posix_spawnattr_setsigmask(attr, &partial) == 0);
                    assert!(posix_spawnattr_getsigmask(attr, out.as_mut_ptr(), slot) == 0);
                }
                assert!(out.assume_init().low == partial.low);
            }
            _ => {
                assert!(posix_spawnattr_destroy(a) == 0);
                assert!(
                    posix_spawnattr_getschedpolicy(a, &mut number) == 38
                        && number == original_number
                );
                assert!(posix_spawnattr_setschedpolicy(a, group) == 38);
                let other = core::ptr::without_provenance_mut(kani::any());
                assert!(posix_spawnattr_getschedparam(a, other) == 38);
                assert!(posix_spawnattr_setschedparam(a, other) == 38);
            }
        }
    }
    let at: usize = kani::any();
    kani::assume(at < 84);
    assert!(o.0[at] == want[at]);
}
