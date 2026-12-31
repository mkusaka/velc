use super::*;
use crate::proof::view::Transfer;

fn order() -> Ordering {
    match kani::any_where(|n: &u8| *n < 5) {
        0 => Ordering::Relaxed,
        1 => Ordering::Acquire,
        2 => Ordering::Release,
        3 => Ordering::AcqRel,
        _ => Ordering::SeqCst,
    }
}

// Compare the signed instance as bit patterns, without narrowing its domain.
macro_rules! exchange_case {
    ($operation:ident, $before:expr, $from:expr, $to:expr, $order:expr $(, $transfer:expr)?) => {{
        if kani::any() {
            let a = AtomicI32::new($before as i32);
            let r = signed::$operation(&a, $from as i32, $to as i32, $order, Tracked::assume_new() $(, $transfer)?);
            (r.map(|x| x as u32).map_err(|x| x as u32), a.into_inner() as u32)
        } else {
            let a = AtomicU32::new($before);
            let r = unsigned::$operation(&a, $from, $to, $order, Tracked::assume_new());
            (r, a.into_inner())
        }
    }};
}

#[kani::proof]
fn check_exchange() {
    let (before, from, to): (u32, u32, u32) = kani::any();
    let instruction_order = order();
    let (r, after) = exchange_case!(exchange, before, from, to, instruction_order,
        Tracked::<&mut Transfer<()>>::assume_new());
    ensures!(exchange);
}

#[kani::proof]
fn check_exchange_weak() {
    let (before, from, to): (u32, u32, u32) = kani::any();
    let instruction_order = order();
    let (r, after) = exchange_case!(exchange_weak, before, from, to, instruction_order);
    ensures!(exchange_weak);
}

#[kani::proof]
fn check_swap() {
    let (before, new): (u32, u32) = kani::any();
    let order = order();
    let (r, after) = if kani::any() {
        let a = AtomicI32::new(before as i32);
        let r = signed::swap(&a, new as i32, order, Tracked::assume_new(), Tracked::<&mut Transfer<()>>::assume_new());
        (r as u32, a.into_inner() as u32)
    } else {
        let a = AtomicU32::new(before);
        let r = unsigned::swap(&a, new, order, Tracked::assume_new());
        (r, a.into_inner())
    };
    ensures!(swap);
}

#[kani::proof]
fn check_recalled() {
    let before: u32 = kani::any();
    let (r, after) = if kani::any() {
        let a = AtomicI32::new(before as i32);
        let r = signed::recalled(&a, Tracked::assume_new());
        (r as u32, a.into_inner() as u32)
    } else {
        let a = AtomicU32::new(before);
        let r = unsigned::recalled(&a, Tracked::assume_new());
        (r, a.into_inner())
    };
    ensures!(recalled);
}
