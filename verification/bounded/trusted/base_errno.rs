use super::*;

#[kani::proof]
fn check_load() {
    let before: i32 = kani::any();
    let mut word = before;
    let r = load(&raw mut word, Tracked::assume_new());
    ensures!(load);
}

struct FrameModel {
    writes: u64,
    last: i32,
}

#[kani::proof]
fn check_store() {
    let before: [i32; 3] = kani::any();
    let mut words = before;
    let code: i32 = kani::any();
    let count: u32 = kani::any();
    let mut frame = FrameModel { writes: u64::from(count), last: kani::any() };
    framed_store(unsafe { words.as_mut_ptr().add(1) }, code, &mut frame);
    ensures!(store);
    kani::assert(words[0] == before[0] && words[2] == before[2], "store neighbors unchanged");
    kani::assert(frame.writes == u64::from(count) + 1, "store frame advanced once");
    kani::assert(frame.last == code, "store frame records operand");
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
