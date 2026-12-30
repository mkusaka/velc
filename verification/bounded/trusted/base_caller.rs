use super::*;

fn raw_slice<const N: usize>() {
    let bytes: [u8; N] = kani::any();
    let r = slice_of(bytes.as_ptr(), N, Tracked::assume_new());
    ensures!(slice_of);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_slice_of() {
    raw_slice::<0>();
    raw_slice::<1>();
    raw_slice::<2>();
    raw_slice::<3>();
    raw_slice::<4>();
}

fn copy_into<const LEN: usize>() {
    let from: [u8; LEN] = kani::any();
    let old: [u8; 4] = kani::any();
    let mut to = old;
    let len = LEN;
    let k = kani::any_where(|k: &usize| *k <= old.len() - len);
    let i = kani::any_where(|i: &usize| *i < old.len());
    copy(&from, to.as_mut_ptr(), k, Ghost::assume_new(), Tracked::assume_new());
    ensures!(copy);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_copy() {
    copy_into::<0>();
    copy_into::<1>();
    copy_into::<2>();
    copy_into::<3>();
    copy_into::<4>();
}

fn room_array<const N: usize>() {
    let old: [u8; N] = kani::any();
    let mut bytes = old;
    let r = Room::over(&mut bytes).array::<N>();
    ensures!(array);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_array() {
    room_array::<1>();
    room_array::<2>();
    room_array::<3>();
    room_array::<4>();
}

#[kani::proof]
fn check_over() {
    let mut bytes: [u8; 4] = kani::any();
    let n = kani::any_where(|i: &usize| *i <= bytes.len());
    let r = Room::over(&mut bytes[..n]);
    ensures!(over);
}

fn string_bytes<const N: usize>() -> [u8; N] {
    let mut bytes: [u8; N] = kani::any();
    for value in &bytes[..N - 1] {
        kani::assume(*value != 0);
    }
    bytes[N - 1] = 0;
    bytes
}

fn first_bytes<const N: usize>() {
    let bytes = string_bytes::<N>();
    let skip = kani::any_where(|i: &usize| *i < N);
    let k = kani::any_where(|i: &usize| *i < N - skip);
    let text = unsafe { Text::bytes(bytes.as_ptr().add(skip)) };
    let r = text.first(k);
    ensures!(first);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_first() {
    first_bytes::<1>();
    first_bytes::<2>();
    first_bytes::<3>();
    first_bytes::<4>();
}

fn ended_slice<const N: usize>() {
    let bytes = string_bytes::<N>();
    let skip = kani::any_where(|i: &usize| *i < N);
    let text = unsafe { Text::bytes(bytes.as_ptr().add(skip)) };
    let r = text.slice();
    ensures!(slice);
}

// core's CStr::from_ptr delegates to foreign strlen, which Kani does not
// implement. Keep the same terminated-memory requirement in this model.
unsafe fn from_ptr<'a>(p: *const core::ffi::c_char) -> &'a CStr {
    let mut n = 0;
    while unsafe { p.add(n).read() } != 0 {
        n += 1;
    }
    unsafe { CStr::from_bytes_with_nul_unchecked(slice::from_raw_parts(p.cast(), n + 1)) }
}

#[kani::proof]
#[kani::stub(CStr::from_ptr, from_ptr)]
#[kani::unwind(6)]
fn check_slice() {
    ended_slice::<1>();
    ended_slice::<2>();
    ended_slice::<3>();
    ended_slice::<4>();
}

fn borrowed<const N: usize>() {
    let bytes: [u8; N] = kani::any();
    let (p, cells) = cells_of(&bytes);
    // Do not turn a null result into a slice before checking that it is nonnull.
    let r = if p.is_null() { &[] } else { slice_of(p, N, cells) };
    ensures!(cells_of);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_cells_of() {
    borrowed::<0>();
    borrowed::<1>();
    borrowed::<2>();
    borrowed::<3>();
    borrowed::<4>();
}
