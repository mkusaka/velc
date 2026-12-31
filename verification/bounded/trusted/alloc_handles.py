"""Single-thread value projections for the allocator's pointer-bearing leaves."""

ROWS = {
    ("velc-alloc", "allocator", "empty"): (
        "ensures r.len() == _len,", "drawer.0.load(Ordering::Relaxed).is_null()",
        "Self(AtomicPtr::new(ptr::null_mut()))", "Self(AtomicPtr::new(ptr::dangling_mut()))"),
    ("velc-alloc", "allocator", "take"): (
        "ensures r.0@.addr != 0 ==> r.1@ is Some && r.1@->0.whole(r.0, self.len()),",
        "r == before && drawer.0.load(Ordering::Relaxed).is_null()",
        "self.0.swap(ptr::null_mut(), Ordering::Acquire)", "self.0.load(Ordering::Acquire)"),
    ("velc-alloc", "allocator", "put"): (
        "requires mapping.whole(base, self.len()),\n        ensures r matches Err(m) ==> m@ == mapping,",
        "r.is_ok() == before.is_null() && after == if before.is_null() { base } else { before }",
        "compare_exchange(ptr::null_mut(), base, Ordering::Release, Ordering::Relaxed)",
        "compare_exchange(ptr::null_mut(), ptr::null_mut(), Ordering::Release, Ordering::Relaxed)"),
    ("velc-alloc", "pool", "look"): (
        "ensures r matches Some(c) ==> c.capacity() == self.capacity(),",
        "r == before.cast_const() && berth.0.load(Ordering::Relaxed) == before",
        "self.0.load(Ordering::Acquire)", "ptr::null_mut::<Class>()"),
    ("velc-alloc", "pool", "fill"): (
        "requires class.capacity() == self.capacity(),",
        "berth.0.load(Ordering::Relaxed).cast_const() == ptr::from_ref(class)",
        "self.0.store(ptr::from_ref(class).cast_mut(), Ordering::Release)",
        "self.0.store(ptr::null_mut(), Ordering::Release)"),
    ("velc-alloc", "pool", "address"): (
        "ensures r.1@.ptr() == r.0, r.1@.is_init(), r.1@.value() == *class,",
        "r == ptr::from_ref(class)",
        "(ptr::from_ref(class), Tracked::assume_new())", "(ptr::null(), Tracked::assume_new())"),
}
HELPERS = {
    ("velc-alloc", "allocator"): ("len", "764a78e0b95d5e053f5beb6b388fe0aa51e5ac355484ca7f31b304f86b23c782"),
    ("velc-alloc", "pool"): ("capacity shape", "f1325d438ac19f39e3218117f62ce688ca5b4ccad5ea323b64f9a7a413e1c4dd"),
}
