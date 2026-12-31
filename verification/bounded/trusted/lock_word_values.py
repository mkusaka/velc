"""Scoped one-thread values for the signed and unsigned lock words."""

EXCHANGE = (
    "requires old(p).id() == id(a),\n"
    "                ensures\n"
    "                    final(p).id() == old(p).id(),\n"
    "                    r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int) && noted(*old(p), *final(p), order),\n"
    "                    r is Err ==> *final(p) == *old(p)"
)
TAIL = "                opens_invariants none\n                no_unwind"
ROWS = {
    ("velc-lock", "word", "exchange"): (
        EXCHANGE + " && r->Err_0 != from,\n"
        "                    r is Ok ==> transferred(*old(transfer), *final(transfer), *old(p), *final(p), order),\n"
        "                    r is Err ==> *final(transfer) == *old(transfer),\n" + TAIL,
        "match r { Ok(_) => before == from && after == to, Err(e) => e != from && after == before }",
        "a.compare_exchange(from, to, order, Ordering::Relaxed)", "a.compare_exchange(from, to ^ 1, order, Ordering::Relaxed)"),
    ("velc-lock", "word", "exchange_weak"): (
        EXCHANGE + ",\n"
        "                    r is Ok ==> transferred(*old(transfer), *final(transfer), *old(p), *final(p), order),\n"
        "                    r is Err ==> *final(transfer) == *old(transfer),\n" + TAIL,
        "match r { Ok(_) => before == from && after == to, Err(_) => after == before }",
        "a.compare_exchange_weak(from, to, order, Ordering::Relaxed)",
        "a.compare_exchange_weak(from, to ^ 1, order, Ordering::Relaxed)"),
    ("velc-lock", "word", "swap"): (
        "requires old(p).id() == id(a),\n                ensures\n"
        "                    final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),\n"
        "                    noted(*old(p), *final(p), order),\n"
        "                    transferred(*old(transfer), *final(transfer), *old(p), *final(p), order),\n" + TAIL,
        "r == before && after == new", "a.swap(new, order)", "a.swap(new ^ 1, order)"),
    ("velc-lock", "word", "recalled"): (
        "requires p.id() == id(a),\n                ensures\n                    !p.relaxed().contains(r as int) ==> p.past().contains(r as int),\n"
        "                    recalls_at(*final(receipt), *p, r as int),\n"
        + TAIL,
        "r == before && after == before", "a.load(Ordering::Acquire)", "a.load(Ordering::Acquire) ^ 1"),
    ("velc-lock", "locked", "new"): (
        "requires state.good(),", "!lock.lock.held() && present == value",
        "UnsafeCell::new(state)", "UnsafeCell::new({ core::mem::forget(state); unsafe { core::mem::zeroed() } })"),
    ("velc-lock", "vm", "words"): (
        "ensures\n        r.2@.constant() == names(), names().inside == unsigned::id(r.0), names().waiting == unsigned::id(r.1),",
        "core::ptr::eq(one, &WORDS[0]) && core::ptr::eq(two, &WORDS[1]) "
        "&& WORDS[0].load(Relaxed) == inside && WORDS[1].load(Relaxed) == waiting",
        "(inside, waiting, Tracked::assume_new())", "(waiting, inside, Tracked::assume_new())"),
}
