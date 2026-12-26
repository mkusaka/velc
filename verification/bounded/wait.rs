//! The list of the threads that wait on a condition: every sequence of up to
//! `STEPS` operations on `NODES` waiters keeps the order of arrival, and links
//! both ways agree with it.
use super::{
    queue::{enqueue, unlink},
    *,
};

const NODES: usize = 3;
const STEPS: usize = 6;

fn waiter() -> Links {
    Links {
        prev: ptr::null_mut(),
        next: ptr::null_mut(),
        left: ptr::null_mut(),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn queue_keeps_the_order() {
    let c = Cond {
        shared: 0,
        seq: AtomicU32::new(0),
        waiters: AtomicU32::new(0),
        clock: 0,
        gate: AtomicU32::new(0),
        head: UnsafeCell::new(ptr::null_mut()),
        reserved: 0,
        tail: UnsafeCell::new(ptr::null_mut()),
    };
    let mut nodes = [waiter(), waiter(), waiter()];
    let base = nodes.as_mut_ptr();
    let (head, tail) = (c.head.get(), c.tail.get());
    // The numbers of the nodes in the list, the first one first.
    let mut model = [NODES; NODES];
    let mut length = 0;
    for _ in 0..STEPS {
        let i: usize = kani::any_where(|i| *i < NODES);
        let place = (0..length).find(|k| model[*k] == i);
        // SAFETY: the nodes live, and the model says which are in the list.
        unsafe {
            if let Some(place) = place {
                unlink(
                    head,
                    tail,
                    base.add(i),
                    Tracked::assume_new(),
                    Ghost::assume_new(),
                );
                length -= 1;
                for k in place..length {
                    model[k] = model[k + 1];
                }
            } else {
                enqueue(
                    head,
                    tail,
                    base.add(i),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                model[length] = i;
                length += 1;
            }
        }
        let at = |k: usize| {
            if k < length {
                unsafe { base.add(model[k]) }
            } else {
                ptr::null_mut()
            }
        };
        // SAFETY: as above.
        unsafe {
            assert!(c.head.get().read() == at(0));
            assert!(
                c.tail.get().read()
                    == if length == 0 {
                        ptr::null_mut()
                    } else {
                        at(length - 1)
                    }
            );
            for k in 0..length {
                assert!((*at(k)).next == at(k + 1));
                assert!((*at(k)).prev == if k == 0 { ptr::null_mut() } else { at(k - 1) });
            }
        }
    }
}
