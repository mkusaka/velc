//! A spin lock in one thread, from any word. EBUSY is the value of the lock.
use super::*;

#[kani::proof]
#[kani::unwind(3)]
fn spin() {
    let mut word: [u32; 2] = kani::any();
    let [old, neighbor] = word;
    let p: *mut AtomicU32 = word.as_mut_ptr().cast();
    unsafe {
        match kani::any::<u8>() {
            0 => assert!(
                pthread_spin_init(p.cast(), kani::any(), Tracked::assume_new()) == 0
                    && word[0] == 0
            ),
            1 => assert!(
                pthread_spin_unlock(
                    &*p,
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                ) == 0
                    && word[0] == 0
            ),
            2 => assert!(pthread_spin_destroy(p) == 0 && word[0] == old),
            3 => {
                kani::assume(old == 0 || old == 16);
                assert!(pthread_spin_trylock(p) as u32 == old && word[0] == 16);
            }
            _ => {
                // Another thread has to release a lock that is taken.
                kani::assume(old == 0);
                assert!(pthread_spin_lock(p) == 0 && word[0] == 16);
            }
        }
    }
    assert!(word[1] == neighbor);
}
