//! hooks: wait crates/velc-lock/src/seen.rs
use super::*;
use crate::pbt::*;

// One thread, which has seen every write: which value is found and which is left.
check!(seen_word, 30000, |d| {
    let mut now = d.number() as u32;
    let a = AtomicU32::new(now);
    for _ in 0..d.size(1, 8) {
        let new = d.number() as u32;
        let from = if d.bool() { now } else { d.number() as u32 };
        let order = d.ordering();
        match d.raw() % 8 {
            0 => {
                ensure!(swap(&a, new, order, tracked(), tracked()) == now);
                now = new;
            }
            1 => match exchange(&a, from, new, order, tracked(), tracked()) {
                Ok(v) => {
                    ensure!(from == now && v == now);
                    now = new;
                }
                Err(v) => ensure!(v != from && v == now),
            },
            2 => match exchange_weak(&a, from, new, order, tracked(), tracked()) {
                Ok(v) => {
                    ensure!(from == now && v == now);
                    now = new;
                }
                Err(v) => ensure!(v == now),
            },
            3 if now < u32::MAX => {
                add_one(&a, tracked(), tracked());
                now += 1;
            }
            4 if now > 0 => {
                ensure!(subtract_one(&a, order, tracked(), tracked()) == now);
                now -= 1;
            }
            5 => ensure!(latest(&a, tracked(), tracked()) == now),
            6 => ensure!(read(&a, d.pick(&[Relaxed, Acquire, SeqCst]), tracked(), tracked()).0 == now),
            _ => {
                write(&a, new, d.pick(&[Relaxed, Release]), tracked(), tracked());
                now = new;
            }
        }
        ensure!(a.load(Relaxed) == now);
    }
});
