//! The queues and the hash table of `<search.h>`.
use super::*;
use velc_base::caller::Text;
use vstd::prelude::Tracked;

const ITEMS: usize = 3;
const NONE: usize = ITEMS;

/// Every sequence of 4 calls of `insque` and `remque` on 3 items keeps the
/// links of a list in both directions.
#[kani::proof]
#[kani::unwind(7)]
fn queue_links() {
    let node = || Node {
        next: ptr::null_mut(),
        prev: ptr::null_mut(),
    };
    let mut items = [node(), node(), node()];
    let base = items.as_mut_ptr();
    let mut model = [NONE; ITEMS];
    let mut length = 0;
    for _ in 0..4 {
        let i = kani::any_where(|i: &usize| *i < ITEMS);
        let place = (0..length).find(|k| model[*k] == i);
        // SAFETY: the items live, and the model says which are in the list.
        unsafe {
            if let Some(place) = place {
                remque(base.add(i), Tracked::assume_new());
                length -= 1;
                for k in place..length {
                    model[k] = model[k + 1];
                }
            } else if length == 0 {
                insque(
                    base.add(i),
                    ptr::null_mut(),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                model[0] = i;
                length = 1;
            } else {
                let after = kani::any_where(|k: &usize| *k < length);
                insque(
                    base.add(i),
                    base.add(model[after]),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                for k in (after + 1..length).rev() {
                    model[k + 1] = model[k];
                }
                model[after + 1] = i;
                length += 1;
            }
            for k in 0..length {
                let at = |k: usize| base.add(model[k]);
                let next = if k + 1 < length {
                    at(k + 1)
                } else {
                    ptr::null_mut()
                };
                let prev = if k > 0 { at(k - 1) } else { ptr::null_mut() };
                assert!((*at(k)).next == next && (*at(k)).prev == prev);
            }
        }
    }
}

fn no_error(_: i32) {}

/// The one letter of a key, or the zero of an empty one. The harnesses have no longer keys.
fn letter(s: &Text<u8>) -> u8 {
    let p = s.place();
    // SAFETY: a string of the harness.
    unsafe {
        let b = p.read();
        assert!(b == 0 || p.add(1).read() == 0);
        b
    }
}

/// `table::same` for such keys. Verus proves it for every key; its loop and its sums of
/// addresses take all memory of the machine here.
fn same_letter(a: &Text<u8>, b: &Text<u8>) -> bool {
    letter(a) == letter(b)
}

/// `table::hash`, likewise.
fn hash_letter(s: &Text<u8>) -> usize {
    match letter(s) {
        0 => 0,
        b => hash_step(0, b),
    }
}

/// `heap::at` without a sum of numbers, which the solver needs far more time for.
fn slot<T>(data: *mut T, i: usize) -> *mut T {
    data.wrapping_add(i)
}

/// An object with 8 slots, or none if there is no memory.
fn made(h: &mut Hdata) -> bool {
    // SAFETY: a new table.
    unsafe { create_r(8, h) == 1 }
}

/// A key of one byte, a key of up to one byte, then a search for a third one.
/// The first key is fixed, so that the others may meet it, follow it or not.
#[kani::proof]
#[kani::stub(velc_base::errno::set_errno, no_error)]
#[kani::stub(heap::at, slot)]
#[kani::stub(table::same, same_letter)]
#[kani::stub(table::hash, hash_letter)]
#[kani::unwind(10)]
fn table_of_any_keys() {
    let keys: [[u8; 2]; 3] = [*b"A\0", [kani::any(), 0], [kani::any(), 0]];
    let mut h = Hdata {
        tab: ptr::null_mut(),
        unused: [0; 2],
    };
    if !made(&mut h) {
        return;
    }
    let mut out = ptr::null_mut();
    let item = |i: usize| Entry {
        key: keys[i].as_ptr().cast_mut().cast(),
        data: ptr::without_provenance_mut(i + 1),
    };
    // SAFETY: keys and table live to the end.
    unsafe {
        assert!(search_r(item(0), 1, &mut out, &mut h, Tracked::assume_new()) == 1);
        assert!(search_r(item(1), 1, &mut out, &mut h, Tracked::assume_new()) == 1);
        let same = keys[1][0] == keys[0][0];
        assert!((*out).data.addr() == if same { 1 } else { 2 });
        let found = search_r(item(2), 0, &mut out, &mut h, Tracked::assume_new()) == 1;
        let expected = (0..2).find(|i| keys[*i][0] == keys[2][0]);
        assert!(found == expected.is_some() && found != out.is_null());
        if let Some(i) = expected {
            assert!((*out).data.addr() == i + 1);
        }
        destroy_r(&mut h);
        assert!(h.tab.is_null());
    }
}

/// Seven keys, of which four want the same slot, make the table grow. Each is
/// then found with its own data, and an absent key is not. The allocator may
/// fail at each step.
#[kani::proof]
#[kani::stub(velc_base::errno::set_errno, no_error)]
#[kani::stub(heap::at, slot)]
#[kani::stub(table::same, same_letter)]
#[kani::stub(table::hash, hash_letter)]
#[kani::unwind(18)]
fn table_grows() {
    let keys = [
        *b"A\0", *b"I\0", *b"Q\0", *b"Y\0", *b"B\0", *b"C\0", *b"D\0", *b"a\0",
    ];
    let mut h = Hdata {
        tab: ptr::null_mut(),
        unused: [0; 2],
    };
    if !made(&mut h) {
        return;
    }
    let mut out = ptr::null_mut();
    let item = |i: usize| Entry {
        key: keys[i].as_ptr().cast_mut().cast(),
        data: ptr::without_provenance_mut(i + 1),
    };
    // SAFETY: keys and table live to the end.
    unsafe {
        for i in 0..6 {
            assert!(search_r(item(i), 1, &mut out, &mut h, Tracked::assume_new()) == 1);
        }
        let grown = search_r(item(6), 1, &mut out, &mut h, Tracked::assume_new()) == 1;
        assert!(grown != out.is_null());
        for i in 0..8 {
            let found = search_r(item(i), 0, &mut out, &mut h, Tracked::assume_new()) == 1;
            assert!(found == (i < 6 || i == 6 && grown));
            assert!(!found || (*out).data.addr() == i + 1);
        }
        destroy_r(&mut h);
    }
}

unsafe extern "C" fn bytes(a: *const c_void, b: *const c_void) -> i32 {
    // SAFETY: elements of two bytes.
    unsafe { i32::from(a.cast::<[u8; 2]>().read() != b.cast::<[u8; 2]>().read()) }
}

/// `lsearch` and `lfind` for any table of up to 4 elements of 2 bytes.
#[kani::proof]
#[kani::stub(velc_base::errno::set_errno, no_error)]
#[kani::unwind(8)]
fn linear_search() {
    let mut table: [[u8; 2]; 5] = kani::any();
    let before = table;
    let key: [u8; 2] = kani::any();
    let mut n = kani::any_where(|n: &usize| *n <= 4);
    let old = n;
    let place = (0..n).find(|i| before[*i] == key);
    let base = table.as_mut_ptr();
    // SAFETY: the table has room for one more element.
    unsafe {
        let k = (&raw const key).cast();
        let found = lfind(k, base.cast(), &mut n, 2, bytes).cast();
        assert!(n == old && found == place.map_or(ptr::null_mut(), |i| base.add(i)));
        let found = lsearch(k, base.cast(), &mut n, 2, bytes).cast();
        assert!(found == base.add(place.unwrap_or(old)));
        assert!(n == old + usize::from(place.is_none()));
    }
    let i = kani::any_where(|i: &usize| *i < 5);
    assert!(
        table[i]
            == if i == old && place.is_none() {
                key
            } else {
                before[i]
            }
    );
}
