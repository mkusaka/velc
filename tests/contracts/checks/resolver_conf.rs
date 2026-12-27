//! hooks: resolver crates/velc-resolver/src/conf.rs
use super::*;
use crate::pbt::*;

check!(literal_addresses, 10000, |d| {
    const CASES: [(&[u8], Option<[u8; 4]>, bool); 9] = [
        (b"1.2.3.4\0", Some([1, 2, 3, 4]), false), (b"255.255.255.255\0", Some([255; 4]), false),
        (b"127.1\0", Some([127, 0, 0, 1]), false), (b"0x7f000001\0", Some([127, 0, 0, 1]), false),
        (b"256.1.1.1\0", None, false), (b"\0", None, false), (b"::\0", None, true), (b"fe80::1:2\0", None, true),
        (b"1:2:3:4:5:6:7\0", None, false),
    ];
    let (text, four, six) = d.pick(&CASES);
    let p = d.place(0, text.len(), 1);
    core::ptr::copy_nonoverlapping(text.as_ptr(), p, text.len());
    let text = caller::Text::bytes(p);
    let out = d.place(1, 16, 1);
    d.remember();
    ensure!(read_ipv4(&text, &mut *out.cast::<[u8; 4]>()) == four.is_some() as i32 && d.kept(out, 4));
    ensure!(four.is_none_or(|ip| out.cast::<[u8; 4]>().read() == ip));
    ensure!((read_ipv6(&text, &mut *out.cast::<[u8; 16]>()) == 1) == six && d.kept(out, 16));
    ensure!(index_of(&caller::Text::bytes(b"lo\0".as_ptr())) != 0 && index_of(&text) == 0);
});
