use super::*;
use crate::tree::Node;

unsafe extern "C" fn order(a: *const c_void, b: *const c_void) -> i32 {
    let (a, b) = unsafe { (a.cast::<i32>().read(), b.cast::<i32>().read()) };
    if a < b { -3 } else if a == b { 0 } else { 7 }
}

#[kani::proof]
fn check_compare() {
    let a: i32 = kani::any();
    let b: i32 = kani::any();
    let (left, right) = (core::ptr::from_ref(&a).cast(), core::ptr::from_ref(&b).cast());
    let mut node = Node { key: right, child: [core::ptr::null_mut(); 2], height: 1 };
    let x = core::ptr::from_mut(&mut node);
    let r = Order(order).compare(left, unsafe { (*x).key }, Ghost::assume_new(), Tracked::assume_new());
    ensures!(compare);
}
