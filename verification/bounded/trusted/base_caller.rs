use super::*;

fn slice<const N: usize>() {
    let bytes: [u8; N] = kani::any();
    let r = slice_of(bytes.as_ptr(), N, Tracked::assume_new());
    kani::assert(r.len() == N && r == bytes, "slice_of ensures");
}

#[kani::proof]
#[kani::unwind(6)]
fn check_slice_of() {
    slice::<0>();
    slice::<1>();
    slice::<2>();
    slice::<3>();
    slice::<4>();
}
