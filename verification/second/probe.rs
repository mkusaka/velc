#![no_std]

// Trial input, not a model of any library function.
#![forbid(unsafe_code)]

pub fn fold(bytes: &[u8], seed: u8) -> u8 {
    let mut i = 0;
    let mut sum = seed;
    while i < bytes.len() {
        sum = sum.wrapping_add(bytes[i]);
        i += 1;
    }
    sum
}
