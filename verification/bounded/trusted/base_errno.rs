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
    let _written = store(&raw mut word, code, Tracked::assume_new());
    ensures!(store);
}

static mut SLOTS: [i32; 2] = [0; 2];

extern "C" fn slot() -> *mut i32 {
    (&raw mut SLOTS).cast()
}

#[kani::proof]
#[kani::stub(__errno_location, slot)]
fn check_place() {
    let expected = (&raw mut SLOTS).cast::<i32>();
    let (r, _) = place();
    ensures!(place);
}
