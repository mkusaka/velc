use super::*;

unsafe extern "C" fn compare_byte(key: *const c_void, item: *const c_void) -> i32 {
    unsafe { i32::from(key.cast::<u8>().read()) - i32::from(item.cast::<u8>().read()) }
}

#[kani::proof]
#[kani::unwind(6)]
fn check_store() {
    let old: [u8; 4] = kani::any();
    let mut items = old;
    let external_before: [u8; 4] = kani::any();
    let mut external = external_before;
    let width = kani::any_where(|n: &usize| *n <= 4);
    let room = if width == 0 { 4 } else { 4 / width };
    let used = kani::any_where(|n: &usize| *n < room);
    let j = kani::any_where(|i: &usize| *i <= 4 - width);
    let i = kani::any_where(|i: &usize| *i < 4);
    let base = items.as_mut_ptr();
    let shared: bool = kani::any();
    let key = unsafe { (if shared { base } else { external.as_mut_ptr() }).add(j) };
    let k = used * width;
    let mut a = unsafe { Array::lend(base, width, room, Ghost::assume_new()) };
    Test { key: key.cast(), cmp: compare_byte }.store(&mut a, unsafe { base.add(k) });
    ensures!(store);
}
