//! hooks: velc-base crates/velc-base/src/vdso.rs
use super::*;
use crate::pbt::*;

// ELF64, little endian. Keep the load address distinct from the file offsets.
check!(vdso_image, 1, |d| {
    let mut buf = [0u8; 8192];
    let base = buf.as_mut_ptr().expose_provenance();
    let image = Image { base, size: buf.len() };
    let bias = 0x1200_0000_1234_0000usize;
    macro_rules! put {
        ($at:expr, $n:expr, $v:expr) => {{
            let at = $at;
            buf[at..at + $n].copy_from_slice(&($v as usize).to_le_bytes()[..$n]);
        }};
    }
    macro_rules! expect {
        ($value:expr) => {{
            let found = find(base, NAME, VERSION).map(|(v, im)| (v, im.base, im.size));
            ensure!(found == $value.map(|v| (v, base, buf.len())));
        }};
    }
    buf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    put!(16, 2, 3);
    put!(18, 2, if cfg!(target_arch = "aarch64") { 183 } else { 62 });
    put!(20, 4, 1);
    put!(32, 8, 64);
    put!(52, 2, 64);
    put!(54, 2, 56);
    put!(56, 2, 2);
    for (p, kind, offset, size) in [(64, 1, 0, 8192), (120, 2, 256, 128)] {
        put!(p, 4, kind);
        put!(p + 4, 4, 5);
        put!(p + 8, 8, offset);
        put!(p + 16, 8, bias + offset);
        put!(p + 32, 8, size);
        put!(p + 40, 8, size);
        put!(p + 48, 8, 8);
    }
    for (at, tag, offset) in [(256, 5, 512), (272, 6, 640), (288, 4, 768),
        (304, 0x6fff_fff0, 832), (320, 0x6fff_fffc, 1024), (336, 1, 896)] {
        put!(at, 8, tag);
        put!(at + 8, 8, bias + offset);
    }
    buf[513..513 + NAME.len()].copy_from_slice(NAME);
    buf[561..561 + VERSION.len()].copy_from_slice(VERSION);
    // Undefined, defined with the wrong version, then the requested symbol.
    for i in 1..=4 {
        let s = 640 + 24 * i;
        put!(s, 4, 1);
        put!(s + 4, 1, 0x12);
        put!(s + 6, 2, i != 1);
        put!(s + 8, 8, bias + 4096 + i);
        put!(832 + 2 * i, 2, if i == 2 { 2 } else { 0x8003 });
    }
    for i in 0..65 {
        let v = 1024 + i * 28;
        put!(v, 2, 1);
        put!(v + 2, 2, i == 0);
        put!(v + 4, 2, if i == 1 { 2 } else { 3 });
        put!(v + 6, 2, 1);
        put!(v + 12, 4, 20);
        put!(v + 16, 4, 28);
        put!(v + 20, 4, if i < 2 { 1 } else { 49 });
    }
    for (i, word) in [1, 4, 1, 0, 2, 3, 0].iter().enumerate() {
        put!(768 + i * 4, 4, *word);
    }
    // A duplicate after DT_NULL must not replace the symbol table.
    put!(368, 8, 6);
    put!(376, 8, bias);
    expect!(Some(4099));
    for (at, n, bad, good) in [(32, 8, (1usize << 56) + 64, 64),
        (54, 2, 312, 56), (56, 2, 1, 2), (64, 4, 0x1000001, 1),
        (72, 8, 1usize << 56, 0), (72, 8, 1, 0), (104, 8, usize::MAX - 4096, 8192), (104, 8, usize::MAX, 8192),
        (128, 8, 0, 256), (256, 8, (1usize << 56) + 5, 5), (256, 8, 1, 5), (272, 8, 1, 6), (288, 8, 0, 4),
        (772, 4, 3, 4), (712, 4, 0x1000001, 1), (718, 2, 0, 1), (712, 4, 2, 1), (720, 8, bias + 8192, bias + 4099),
        (1040, 4, 0, 28), (838, 2, 2, 0x8003), (561 + VERSION.len(), 1, 1, 0)] {
        put!(at, n, bad);
        expect!(None);
        put!(at, n, good);
    }
    // The last complete dynamic record is usable even without a terminator.
    buf.copy_within(256..336, 8112);
    put!(128, 8, 8112);
    expect!(Some(4099));
    put!(104, 8, 8191);
    let short = find(base, NAME, VERSION).map(|(v, im)| (v, im.base, im.size));
    ensure!(short == Some((4098, base, 8191)));
    put!(104, 8, 8192);
    put!(128, 8, 256);
    put!(718, 2, 256);
    expect!(Some(4099));
    put!(718, 2, 1);
    put!(672, 8, bias + 255);
    expect!(Some(4099));
    for info in 0..=255 {
        put!(716, 1, info);
        expect!(matches!(info, 0x10 | 0x12 | 0x20 | 0x22 | 0xa0 | 0xa2).then_some(4099));
    }
    put!(716, 1, 0x12);
    for (tag, original) in [(304, 0x6fff_fff0), (320, 0x6fff_fffc)] {
        put!(tag, 8, 1);
        expect!(Some(4098));
        put!(tag, 8, original);
    }
    // GNU only: the largest bucket starts at symbol two and ends at three.
    put!(288, 8, 1);
    expect!(None);
    put!(336, 8, 0x6fff_fef5);
    for (i, word) in [2, 1, 1, 5, 0, 0, 2, 1, 1, 6, 9].iter().enumerate() {
        put!(896 + i * 4, 4, *word);
    }
    ensure!(gnu_count(image, 896) == 4);
    expect!(Some(4099));
    put!(288, 8, 4);
    put!(772, 4, 3);
    expect!(None);
    for (at, bad, good) in [(896, 0, 2), (896, 8193, 2), (900, 3, 1), (920, 8192, 2)] {
        put!(at, 4, bad);
        ensure!(gnu_count(image, 896) == 0);
        put!(at, 4, good);
    }
    for head in [0, 1, 8191, 8192] {
        put!(900, 4, head);
        put!(920, 4, head);
        put!(924, 4, 0);
        ensure!(gnu_count(image, 896) == if head == 1 || head == 8191 { head + 1 } else { 0 });
    }
    put!(900, 4, 1);
    put!(920, 4, 1);
    put!(896, 4, 8192);
    ensure!(gnu_count(image, 896) == 0);
    put!(1096, 4, 0);
    for (at, n, bad, good) in [(1084, 2, 259, 3), (1092, 4, 0x1000014, 20),
        (1100, 4, 0x1000031, 49), (1040, 4, 0x100001c, 28)] {
        put!(at, n, bad);
        ensure!(!version(image, 1024, 512, 3, VERSION));
        put!(at, n, good);
    }
    put!(1096, 4, 28);
    for i in 2..64 {
        put!(1028 + i * 28, 2, 4);
        ensure!(version(image, 1024, 512, 3, VERSION) == (i < 63));
    }
    put!(1028 + 63 * 28, 2, 0x8003);
    ensure!(version(image, 1024, 512, 3, VERSION));
});

check!(vdso_byte, 10000, |d| {
    d.fill(0);
    let size = d.size(1, 200);
    let p = d.place(0, size, 1);
    let at = d.size(0, size - 1);
    ensure!(load(Image { base: p.addr(), size }, at) == *p.add(at));
});
