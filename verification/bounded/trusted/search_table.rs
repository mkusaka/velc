use super::*;

#[kani::proof]
fn check_field() {
    let mut slot = core::mem::MaybeUninit::<Hdata>::uninit();
    let h = slot.as_mut_ptr();
    let (p, _) = unsafe { field(h) };
    ensures!(field);
}

#[kani::proof]
fn check_kept() {
    let mut slot = Hdata { tab: core::ptr::null_mut(), unused: kani::any() };
    let h = core::ptr::from_mut(&mut slot);
    let (p, _, _) = unsafe { kept(h) };
    ensures!(kept);
}

fn key_string<const N: usize>() {
    let mut bytes: [u8; N] = kani::any();
    for b in &bytes[..N - 1] {
        kani::assume(*b != 0);
    }
    bytes[N - 1] = 0;
    let before = bytes;
    let i = kani::any_where(|i: &usize| *i < N);
    let text = key(bytes.as_mut_ptr().cast(), Tracked::assume_new());
    let n = text.byte_len();
    ensures!(key);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_key() {
    key_string::<1>();
    key_string::<2>();
    key_string::<3>();
    key_string::<4>();
}
