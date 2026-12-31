//! hooks: velc-lock crates/velc-lock/src/word.rs
use super::*;
use crate::pbt::*;
use Ordering::*;

// One thread: which value is found and which is left. The orders are for others to see.
macro_rules! word_check {
    ($name:ident, $module:ident, $atomic:ident, $value:ident $(, $transfer:expr)?) => {
        fn $name(d: &mut Draw) -> Outcome {
            let mut now = d.number() as $value;
            let a = $atomic::new(now);
            for _ in 0..d.size(1, 8) {
                let new = d.number() as $value;
                let from = if d.bool() { now } else { d.number() as $value };
                let order = d.ordering();
                match d.raw() % 4 {
                    0 => {
                        ensure!($module::swap(&a, new, order, tracked() $(, $transfer)?) == now);
                        now = new;
                    }
                    1 => match $module::exchange(&a, from, new, order, tracked() $(, $transfer)?) {
                        Ok(v) => {
                            ensure!(from == now && v == now);
                            now = new;
                        }
                        Err(v) => ensure!(v != from && v == now),
                    },
                    2 => match $module::exchange_weak(&a, from, new, order, tracked()) {
                        Ok(v) => {
                            ensure!(from == now && v == now);
                            now = new;
                        }
                        Err(v) => ensure!(v == now),
                    },
                    _ => ensure!($module::recalled(&a, tracked()) == now),
                }
                ensure!(a.load(Relaxed) == now);
            }
            Outcome::Good
        }
    };
}
word_check!(
    signed_facts,
    signed,
    AtomicI32,
    i32,
    tracked::<&mut super::super::view::Transfer<()>>()
);
word_check!(
    unsigned_facts,
    unsigned,
    AtomicU32,
    u32,
    tracked::<&mut super::super::view::Transfer<super::super::Storage>>()
);
check!(signed_word, 20000, |d| { return signed_facts(d) });
check!(unsigned_word, 20000, |d| { return unsigned_facts(d) });
