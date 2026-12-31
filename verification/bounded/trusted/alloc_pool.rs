use super::*;

fn any_class() -> &'static Class {
    let i = kani::any_where(|i: &usize| *i < CLASSES.len());
    &CLASSES[i]
}

#[kani::proof]
fn check_look() {
    let before = if kani::any() { ptr::null_mut() } else { ptr::from_ref(any_class()).cast_mut() };
    let berth = Berth(AtomicPtr::new(before));
    let r = match berth.look() { Some(class) => ptr::from_ref(class), None => ptr::null() };
    ensures!(look);
}

#[kani::proof]
fn check_fill() {
    let class = any_class();
    let berth = Berth(AtomicPtr::new(ptr::null_mut()));
    berth.fill(class);
    ensures!(fill);
}

#[kani::proof]
fn check_address() {
    let class = any_class();
    let (r, _) = address(class);
    ensures!(address);
}
