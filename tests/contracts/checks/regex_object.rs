//! hooks: regex crates/velc-regex/src/object.rs
use super::*;
use crate::pbt::*;

check!(regex_fields, 1000, |d| {
    let r = d.place(0, size_of::<Regex<u64>>(), 8).cast::<Regex<u64>>();
    d.remember();
    let (count, opaque, ..) = fields(r);
    // As in the header: the count is first and the pointer is next.
    ensure!(count.addr() == r.addr() && opaque.addr() == r.addr() + 8);
    ensure!(kept(r).0 == opaque && lent(r).0 == opaque.cast_const() && d.kept(r.cast(), 0));
});
