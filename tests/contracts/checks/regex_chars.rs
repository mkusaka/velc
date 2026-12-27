//! hooks: regex crates/velc-regex/src/chars.rs
use super::*;
use crate::pbt::*;

check!(regex_class, 5000, |d| {
    const NAMES: [(&[u8], bool); 8] = [
        (b"alnum", true), (b"digit", true), (b"xdigit", true), (b"space", true), (b"", false), (b"digi", false),
        (b"digits", false), (b"abcdefghijklmn", false),
    ];
    let (name, known) = d.pick(&NAMES);
    let p = d.place(0, CLASS_NAME_MAX + 1, 1).cast::<[u8; CLASS_NAME_MAX + 1]>();
    p.write([0; CLASS_NAME_MAX + 1]);
    (&mut *p)[..name.len()].copy_from_slice(name);
    ensure!((class_of(&*p) != 0) == known);
    ensure!(super::string(p.cast()).0 == p.cast());
});
