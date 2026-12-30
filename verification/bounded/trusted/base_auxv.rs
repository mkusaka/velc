use super::*;
use core::mem::MaybeUninit;

fn slot<const N: usize>() {
    let mut entry = [0; N];
    let mut vector = [core::ptr::null_mut(); N];
    for (p, c) in vector[..N - 1].iter_mut().zip(&mut entry) {
        *p = c;
    }
    let i = kani::any_where(|i: &usize| *i < N);
    // Slots::bits represents all entries including the final null.
    let b = unsafe { present(vector.as_ptr(), i, Tracked::assume_new()) };
    kani::assert(b == (i != N - 1), "present ensures");
}

#[kani::proof]
#[kani::unwind(5)]
fn check_present() {
    slot::<1>();
    slot::<2>();
    slot::<3>();
    slot::<4>();
}

fn pair<const N: usize>() {
    let mut tags: [usize; N] = kani::any();
    let values: [usize; N] = kani::any();
    let mut words = [[MaybeUninit::<usize>::uninit(); 2]; N];
    tags[N - 1] = 0;
    for (i, word) in words.iter_mut().enumerate() {
        word[0].write(tags[i]);
        if i != N - 1 {
            kani::assume(tags[i] != 0);
            word[1].write(values[i]);
        }
    }
    let i = kani::any_where(|i: &usize| *i < N);
    // Pairs::words includes AT_NULL, whose value must not be loaded.
    let r = unsafe { read_pair(words.as_ptr().cast(), i, Tracked::assume_new()) };
    kani::assert(r.0 == tags[i] && (r.0 == 0 || r.1 == values[i]), "read_pair ensures");
}

#[kani::proof]
#[kani::unwind(5)]
fn check_read_pair() {
    pair::<1>();
    pair::<2>();
    pair::<3>();
    pair::<4>();
}
