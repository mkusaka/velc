use super::*;

#[kani::proof]
fn check_load() {
    let before: i32 = kani::any();
    let mut word = before;
    let r = load(&raw mut word, Tracked::assume_new());
    ensures!(load);
}

#[kani::proof]
fn check_store() {
    let mut word: i32 = kani::any();
    let code: i32 = kani::any();
    store(&raw mut word, code, Tracked::assume_new());
    ensures!(store);
}
