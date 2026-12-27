//! hooks: termios crates/velc-termios/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(terminal_number, 300, |d| {
    ensure!(get_ioc(-1, 0x8004_5430) == Err(9) && get_ioc(-1, 0x5429) == Err(9) && get_ioc(-1, 0x540f) == Err(9));
    let null = c::open(c"/dev/null".as_ptr().cast(), 0);
    ensure!(get_ioc(null, 0x8004_5430) == Err(25));
    c::close(null);
    // Two terminals have two numbers, and each has a file with the number as its name.
    let (a, b) = (posix_openpt(0x102), posix_openpt(0x102));
    ensure!(a >= 0 && b >= 0);
    let (Ok(m), Ok(n)) = (get_ioc(a, 0x8004_5430), get_ioc(b, 0x8004_5430)) else { return Outcome::Bad(line!()) };
    ensure!(m != n && m >= 0 && unlockpt(a) == 0);
    let (name, len) = name_bytes(m as u32);
    ensure!(name[len] == 0);
    let to = c::open(name.as_ptr(), 0x102);
    ensure!(to >= 0 && get_ioc(to, 0x8004_5430).is_err());
    for fd in [to, a, b] {
        c::close(fd);
    }
    let k = d.size(0, 20);
    ensure!(front(&name, k).len() == k && front(&name, k).as_ptr() == name.as_ptr());
});
