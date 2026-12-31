use super::*;

#[kani::proof]
fn check_words() {
    let (inside, waiting): (u32, u32) = kani::any();
    WORDS[0].store(inside, Relaxed);
    WORDS[1].store(waiting, Relaxed);
    let (one, two, _) = words();
    ensures!(words);
}
