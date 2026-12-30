use super::*;

fn check_strings<const N: usize>() {
    for mut word in 0..255u32.pow(N as u32 - 1) {
        let mut bytes = [0u8; N];
        for b in &mut bytes[..N - 1] {
            *b = (word % 255 + 1) as u8;
            word /= 255;
        }
        let before = bytes;
        for skip in 0..N {
            let text = unsafe { Text::bytes(bytes.as_mut_ptr().add(skip)) };
            let r = text.slice();
            ensures!(slice);
        }
    }
}

#[test]
fn cstr_slice() {
    check_strings::<1>();
    check_strings::<2>();
    check_strings::<3>();
    check_strings::<4>();
}
