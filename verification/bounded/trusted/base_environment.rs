use super::*;

fn byte<const N: usize>() {
    let mut text: [u8; N] = kani::any();
    for value in &text[..N - 1] {
        kani::assume(*value != 0);
    }
    text[N - 1] = 0;
    let before = text;
    let idx = kani::any_where(|i: &usize| *i < N);
    // Text::bytes is the initialized string through its first zero.
    let r = unsafe { read_byte(text.as_mut_ptr(), idx, Tracked::assume_new()) };
    ensures!(read_byte);
}

#[kani::proof]
#[kani::unwind(5)]
fn check_read_byte() {
    byte::<1>();
    byte::<2>();
    byte::<3>();
    byte::<4>();
}

fn entry<const N: usize>() {
    let texts: [[u8; 2]; 2] = [[kani::any(), 0], [kani::any(), 0]];
    let mut vector = [ptr::null_mut(); N];
    for place in &mut vector[..N - 1] {
        *place = if kani::any() { texts[0].as_ptr() } else { texts[1].as_ptr() }.cast_mut();
    }
    let before = vector;
    let idx = kani::any_where(|i: &usize| *i < N);
    // Vector::env omits the final null. Rust pointer equality below observes
    // address/nullness, not the non-null pointer's Verus provenance.
    let p = unsafe { record(vector.as_mut_ptr(), idx, Tracked::assume_new()) };
    ensures!(record);
}

#[kani::proof]
#[kani::unwind(5)]
fn check_record() {
    entry::<1>();
    entry::<2>();
    entry::<3>();
    entry::<4>();
}
