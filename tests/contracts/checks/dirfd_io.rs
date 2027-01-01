//! hooks: dirfd crates/velc-dirfd/src/io.rs
use super::*;
use crate::pbt::*;

check!(identity_query, 1000, |d| {
    unsafe extern "C" {
        #[link_name = "getuid"] fn linked_uid() -> u32;
        #[link_name = "getgid"] fn linked_gid() -> u32;
        #[link_name = "geteuid"] fn linked_euid() -> u32;
        #[link_name = "getegid"] fn linked_egid() -> u32;
        #[link_name = "getpgrp"] fn linked_pgrp() -> i32;
    }
    let (nr, local, linked) = match d.raw() % 5 {
        0 => (102, getuid(), linked_uid()),
        1 => (104, getgid(), linked_gid()),
        2 => (107, geteuid(), linked_euid()),
        3 => (108, getegid(), linked_egid()),
        _ => (121, getpgrp() as u32, linked_pgrp() as u32),
    };
    ensure!(local == linked && raw(nr, 0, 0, 0, 0) as u32 == linked);
    #[cfg(target_arch = "aarch64")]
    {
        let native = match nr { 102 => 174, 104 => 176, 107 => 175, 108 => 177, _ => 155 };
        ensure!(crate::arch::native_syscall(native, 0, 0, 0, 0, 0, 0) as u32 == linked);
    }
});

check!(dirfd_entries, 1000, |d| {
    d.fill(0);
    let p = d.place(0, checks::DIR_CAP, 1);
    d.remember();
    let bytes = &mut *p.cast::<[u8; checks::DIR_CAP]>();
    let fd = c::open(c"/proc/self".as_ptr().cast(), 0x80000);
    let n = entries(fd, bytes);
    ensure!(0 < n && n <= checks::DIR_CAP && d.kept(p, n));
    // Whole records: each says how long it is.
    let mut at = 0;
    while at < n {
        ensure!(at + 19 < n);
        at += u16::from_le_bytes([bytes[at + 16], bytes[at + 17]]) as usize;
    }
    ensure!(at == n);
    c::close(fd);
    let r = entries(fd, bytes);
    ensure!(r.wrapping_neg() == 9);
});
