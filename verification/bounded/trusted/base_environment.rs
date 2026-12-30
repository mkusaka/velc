use super::*;

fn byte<const N: usize>() {
    let mut text: [u8; N] = kani::any();
    for value in &text[..N - 1] {
        kani::assume(*value != 0);
    }
    text[N - 1] = 0;
    let idx = kani::any_where(|i: &usize| *i < N);
    // Text::bytes is the initialized string through its first zero.
    let r = unsafe { read_byte(text.as_ptr(), idx, Tracked::assume_new()) };
    kani::assert(r == text[idx], "read_byte ensures");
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
    let idx = kani::any_where(|i: &usize| *i < N);
    // Vector::env omits the final null. The pointers are only read.
    let p = unsafe { record(vector.as_ptr(), idx, Tracked::assume_new()) };
    kani::assert(if idx == N - 1 { p.is_null() } else { p == vector[idx] }, "record ensures");
}

#[kani::proof]
#[kani::unwind(5)]
fn check_record() {
    entry::<1>();
    entry::<2>();
    entry::<3>();
    entry::<4>();
}
