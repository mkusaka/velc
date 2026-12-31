"""Single-thread value projections of the lock's trusted atomic leaves."""

EXCHANGE = (
    "requires old(p).id() == unsigned::id(a), ready(*old(eyes), unsigned::id(a), from as int, order),\n"
    "    ensures\n"
    "        final(p).id() == old(p).id(), wider(*old(eyes), *final(eyes)),\n"
    "        r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int)\n"
    "            && passes(*old(p), *final(p), *old(eyes), *final(eyes), order),\n"
    "        r is Err ==> *final(p) == *old(p) && "
)
TAIL = "    opens_invariants none\n    no_unwind"
ROWS = {
    ("velc-lock", "seen", "exchange"): (
        EXCHANGE + "r->Err_0 != from && no_looser(*old(eyes), *final(eyes)),\n" + TAIL,
        "match r { Ok(_) => before == from && after == to, Err(e) => e != from && after == before }",
        "a.compare_exchange(from, to, order, Relaxed)", "a.compare_exchange(from, to ^ 1, order, Relaxed)"),
    ("velc-lock", "seen", "exchange_weak"): (
        EXCHANGE + "no_looser(*old(eyes), *final(eyes)),\n" + TAIL,
        "match r { Ok(_) => before == from && after == to, Err(_) => after == before }",
        "a.compare_exchange_weak(from, to, order, Relaxed)", "a.compare_exchange_weak(from, to ^ 1, order, Relaxed)"),
    ("velc-lock", "seen", "swap"): (
        "requires old(p).id() == unsigned::id(a), gives(order),\n    ensures\n"
        "        final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),\n"
        "        passes(*old(p), *final(p), *old(eyes), *final(eyes), order),\n" + TAIL,
        "r == before && after == new", "a.swap(new, order)", "a.swap(new ^ 1, order)"),
    ("velc-lock", "seen", "add_one"): (
        "requires old(p).id() == unsigned::id(a), old(p).value() < u32::MAX,\n    ensures\n"
        "        final(p).id() == old(p).id(), changed(*old(p), *final(p), old(p).value() + 1),\n"
        "        passes(*old(p), *final(p), *old(eyes), *final(eyes), SeqCst),\n" + TAIL,
        "after == before + 1", "a.fetch_add(1, SeqCst)", "a.fetch_add(0, SeqCst)"),
    ("velc-lock", "seen", "subtract_one"): (
        "requires old(p).id() == unsigned::id(a), old(p).value() > 0, gives(order),\n    ensures\n"
        "        r == old(p).value(), final(p).id() == old(p).id(), changed(*old(p), *final(p), r - 1),\n"
        "        passes(*old(p), *final(p), *old(eyes), *final(eyes), order),\n" + TAIL,
        "r == before && after == r - 1", "a.fetch_sub(1, order)", "a.fetch_sub(0, order)"),
    ("velc-lock", "seen", "latest"): (
        "requires old(p).id() == unsigned::id(a),\n    ensures\n"
        "        r == old(p).value(), final(p).id() == old(p).id(), changed(*old(p), *final(p), r as int),\n"
        "        passes(*old(p), *final(p), *old(eyes), *final(eyes), SeqCst),\n" + TAIL,
        "r == before && after == before", "a.fetch_add(0, SeqCst)", "a.fetch_add(1, SeqCst)"),
    ("velc-lock", "seen", "read"): (
        "requires p.id() == unsigned::id(a), order is Relaxed || gets(order) && !(order is AcqRel),\n    ensures\n"
        "        old(eyes).sees(p.id()) <= r.1@ < log(*p).len(), 0 <= r.1@, r.0 == log(*p)[r.1@],\n"
        "        wider(*old(eyes), *final(eyes)), final(eyes).sees(p.id()) >= r.1@,\n"
        "        gets(order) && r.1@ == log(*p).len() - 1 ==> forall|w: int| #[trigger] final(eyes).sees(w) >= carries(*p, w),\n"
        "        forall|w: int| #[trigger] final(eyes).adrift(w) ==>\n"
        "            old(eyes).adrift(w) || w == p.id() && order is Relaxed,\n" + TAIL,
        "r == before", "a.load(order)", "a.load(order) ^ 1"),
    ("velc-lock", "seen", "write"): (
        "requires\n"
        "        old(p).id() == unsigned::id(a), old(eyes).sees(old(p).id()) >= log(*old(p)).len() - 1,\n"
        "        order is Release,\n    ensures\n"
        "        final(p).id() == old(p).id(), changed(*old(p), *final(p), new as int),\n"
        "        wider(*old(eyes), *final(eyes)), final(eyes).sees(old(p).id()) >= log(*old(p)).len(),\n"
        "        moored(*final(eyes)),\n" + TAIL,
        "after == new", "a.store(new, order)", "a.store(new ^ 1, order)"),
}

WORD_EXCHANGE = (
    "requires old(p).id() == id(a),\n"
    "                ensures\n"
    "                    final(p).id() == old(p).id(),\n"
    "                    r is Ok ==> old(p).value() == from && changed(*old(p), *final(p), to as int) && noted(*old(p), *final(p), order),\n"
    "                    r is Err ==> *final(p) == *old(p)"
)
WORD_TAIL = "                opens_invariants none\n                no_unwind"
ROWS.update({
    ("velc-lock", "word", "exchange"): (
        WORD_EXCHANGE + " && r->Err_0 != from,\n" + WORD_TAIL,
        "match r { Ok(_) => before == from && after == to, Err(e) => e != from && after == before }",
        "a.compare_exchange(from, to, order, Ordering::Relaxed)", "a.compare_exchange(from, to ^ 1, order, Ordering::Relaxed)"),
    ("velc-lock", "word", "exchange_weak"): (
        WORD_EXCHANGE + ",\n" + WORD_TAIL,
        "match r { Ok(_) => before == from && after == to, Err(_) => after == before }",
        "a.compare_exchange_weak(from, to, order, Ordering::Relaxed)",
        "a.compare_exchange_weak(from, to ^ 1, order, Ordering::Relaxed)"),
    ("velc-lock", "word", "swap"): (
        "requires old(p).id() == id(a),\n                ensures\n"
        "                    final(p).id() == old(p).id(), r == old(p).value(), changed(*old(p), *final(p), new as int),\n"
        "                    noted(*old(p), *final(p), order),\n" + WORD_TAIL,
        "r == before && after == new", "a.swap(new, order)", "a.swap(new ^ 1, order)"),
    ("velc-lock", "word", "recalled"): (
        "requires p.id() == id(a),\n                ensures !p.relaxed().contains(r as int) ==> p.past().contains(r as int),\n"
        + WORD_TAIL,
        "r == before && after == before", "a.load(Ordering::Acquire)", "a.load(Ordering::Acquire) ^ 1"),
})

HELPERS = {
    ("velc-lock", "seen"): ("ready wider moored no_looser passes moored_but",
                            "52ee873fb57da920f0a0cc08504a31969a3ad93497ac91d40e1dd23d87212c80"),
    ("velc-lock", "word"): ("gives gets changed value id log noted past relaxed",
                            "b2ae535db997ad39d2a72622ccde4735d44a9eb86535a8e341e06185722cd8b2"),
}
