//! hooks: pie crates/velc-pie/src/standalone.rs
use super::*;
use crate::pbt::*;
use super::PAGE;

// The structures may lie at any address.
check!(pie_loads, 10000, |d| {
    d.fill(0);
    let p = d.place(0, 64, 1);
    macro_rules! same {
        ($t:ty, $f:ident, $n:expr) => {
            let v: $t = $f(p.addr());
            let bytes = (&raw const v).cast::<u8>();
            // All members together are the whole structure, so no byte is padding.
            ensure!(size_of::<$t>() == $n && (0..$n).all(|i| *bytes.add(i) == *p.add(i)));
        };
    }
    same!(Header, header, 64);
    same!(Phdr, program, 56);
    same!(Dynamic, dynamic, 16);
    same!(Rela, relocation, 24);
    same!(usize, packed, 8);
});

check!(pie_stores, 20000, |d| {
    d.fill(0);
    let n = d.size(24, 200);
    let p = d.place(0, n, 1);
    let i = d.size(0, n - 8);
    let at = p.add(i);
    let elf = Image {
        ro: Window { lo: 1, hi: 2 },
        rw: Window { lo: p.addr(), hi: p.addr() + n },
        more: None,
        tags: if i >= 16 { Window { lo: p.addr(), hi: p.addr() + 16 } } else { Window { lo: at.addr() + 8, hi: at.addr() + 9 } },
        locked: None,
    };
    let (base, value) = (d.number() as usize, d.number() as usize);
    let before = at.cast::<usize>().read_unaligned();
    d.remember();
    adjust(base, &elf, at.addr());
    ensure!(at.cast::<usize>().read_unaligned() == before.wrapping_add(base) && d.kept(at, 8));
    publish(base, &elf, &Rela { offset: at.addr().wrapping_sub(base), info: RELATIVE, addend: value.wrapping_sub(base) }, at.addr(), value);
    ensure!(at.cast::<usize>().read_unaligned() == value && d.kept(at, 8));
});

check!(pie_seal, 500, |d| {
    let size = PAGE * d.size(1, 3);
    let p = pages(size + PAGE);
    p.write(7);
    ensure!(seal(Window { lo: p.addr(), hi: p.addr() + size }, p.addr(), size));
    // The kernel may not write there any more, but behind it; the bytes are the same.
    let fd = file(b"xy");
    ensure!(c::read(fd, p.add(size - 1), 1) == -1 && errno_now() == 14 && c::read(fd, p.add(size), 1) == 1 && p.read() == 7);
    c::close(fd);
    ensure!(c::munmap(p.cast(), size + PAGE) == 0);
    ensure!(!seal(Window { lo: p.addr(), hi: p.addr() + size }, p.addr(), size));
});
