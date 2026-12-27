//! hooks: resolver crates/velc-resolver/src/query.rs
use super::*;
use crate::pbt::*;

check!(encoded_query, 5000, |d| {
    let code = d.number() as i32;
    set_h_errno(code);
    ensure!(*super::__h_errno_location() == code);
    const NAMES: [(&[u8], &[u8]); 4] =
        [(b"a.bc\0", b"\x01a\x02bc\0"), (b"a.bc.\0", b"\x01a\x02bc\0"), (b".\0", b"\0"), (b"a..b\0", b"")];
    let (name, wire) = d.pick(&NAMES);
    let out = d.place(0, 280, 1);
    let (class, kind) = (d.size(0, 255) as i32, d.size(0, 255) as i32);
    d.remember();
    let r = encode(&Text::bytes(name.as_ptr()), class, kind, &mut *out.cast::<[u8; 280]>());
    ensure!(d.kept(out, 280));
    if wire.is_empty() {
        ensure!(r == -1);
        return Outcome::Good;
    }
    let packet = core::slice::from_raw_parts(out, 280);
    ensure!(r as usize == 12 + wire.len() + 4 && packet[2..12] == [1, 32, 0, 1, 0, 0, 0, 0, 0, 0]);
    ensure!(&packet[12..12 + wire.len()] == wire && packet[12 + wire.len()..r as usize] == [0, kind as u8, 0, class as u8]);
});
