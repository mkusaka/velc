//! hooks: crypt crates/velc-crypt/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(crypt_shared, 1000, |d| {
    let p = shared();
    ensure!(!p.is_null() && p == shared());
    let (i, c) = (d.size(0, 127), d.byte());
    p.add(i).write(c);
    ensure!(*shared().add(i) == c);
});

// The setting decides nothing here: the method that the kind names refuses the mark of another.
check!(crypt_elsewhere, 300, |d| {
    let (key, n) = some_string(d, 0, 300);
    let (kind, mark, digits) = d.pick(&[(Kind::Md5, b'1', 22), (Kind::Sha256, b'5', 43), (Kind::Sha512, b'6', 86)]);
    let right = d.raw() % 8 != 0;
    let text = [b'$', if right { mark } else { b'7' }, b'$', b's', b'a', b'l', b't', b'$', 0];
    let setting = d.place(1, text.len(), 1);
    setting.copy_from(text.as_ptr(), text.len());
    d.fill(2);
    let data = d.place(2, 122, 1);
    d.remember();
    let r = elsewhere(kind, key, setting, data);
    if right && (n <= 256 || mark == b'1') {
        ensure!(r == data && d.kept(data, 8 + digits + 1) && *data.add(8 + digits) == 0);
        ensure!(core::slice::from_raw_parts(data, 8) == &text[..8]);
    } else {
        ensure!(r != data && *r == b'*' && d.kept(data, 0));
    }
});
