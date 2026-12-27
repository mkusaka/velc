//! hooks: resolver crates/velc-resolver/src/hostent.rs
use super::*;
use crate::pbt::*;

// Numbers only, so that nothing asks the network.
check!(host_buffers, 2000, |d| {
    let size = d.size(32, 600);
    let block = d.place(0, size, 8);
    let (mut result, mut code) = (ptr::null_mut(), 0);
    d.remember();
    let r = by_name(c"127.0.0.1".as_ptr().cast(), 2, block, size, tracked(), &mut result, &mut code);
    ensure!(d.kept(block, size) && (r == 0) == !result.is_null() && (r == 0 || r == 34));
    ensure!(r == 0 || size < 500);
    if r == 0 {
        let h = &*result;
        ensure!(result.cast() == block && h.family == 2 && h.width == 4);
        ensure!((*h.addresses).cast::<[u8; 4]>().read() == [127, 0, 0, 1] && (*h.addresses.add(1)).is_null());
    }
});

// The hosts file has a name for this address, or the test machine is strange.
check!(host_of_loopback, 5, |d| {
    let block = d.place(0, 1000, 8);
    let (mut result, mut code) = (ptr::null_mut(), 0);
    d.remember();
    let r = by_address([127u8, 0, 0, 1].as_ptr(), 4, 2, block, 1000, tracked(), &mut result, &mut code);
    ensure!(d.kept(block, 1000) && (result.is_null() || r == 0 && result.cast() == block));
});
