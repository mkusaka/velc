"""Reviewed executable projections for search, AVL, allocation and lock leaves."""

ROWS = {
    ("velc-search", "array", "matches"): (
        "requires 0 <= i < a.items().len(), at == a.spot(i), self.takes(a.base(), a.width()),\n"
        "        ensures self.steady() ==> r == self.equal(at),",
        "r == (key == items[i])", "(self.cmp)(self.key, at.cast()) == 0", "(self.cmp)(self.key, at.cast()) != 0"),
    ("velc-search", "array", "store"): (
        "requires\n"
        "            old(a).items().len() < old(a).room(), at == old(a).spot(old(a).items().len() as int),\n"
        "            self.sized(old(a).width()),\n"
        "        ensures\n"
        "            final(a).items() == old(a).items().push(self.content()), final(a).room() == old(a).room(),\n"
        "            final(a).base() == old(a).base(), final(a).width() == old(a).width(),",
        "a.base == base && a.width == width && items[i] == if (k..k + width).contains(&i) { "
        "if shared { old[j + i - k] } else { external[j + i - k] } "
        "} else { old[i] }",
        "core::ptr::copy(self.key.cast::<u8>(), at, a.width)",
        "core::ptr::copy(self.key.cast::<u8>(), at, a.width.saturating_sub(1))"),
    ("velc-search", "table", "field"): (
        "requires seated(h),\n    ensures r.0 == h as *mut *mut Table, r.1@.ptr() == r.0,",
        "p == h.cast()", "&raw mut (*h).tab", "(&raw mut (*h).unused).cast()"),
    ("velc-search", "table", "kept"): (
        "requires seated(h),\n    ensures\n"
        "        r.0 == h as *mut *mut Table, r.1@.ptr() == r.0, r.1@.is_init(),\n"
        "        r.1@.value()@.addr != 0 ==> r.2@ is Some && (r.2@->0).valid(r.1@.value()),",
        "p == h.cast()", "&raw mut (*h).tab", "(&raw mut (*h).unused).cast()"),
    ("velc-search", "table", "key"): (
        "requires _lent.at() == p,\n    ensures r.rest() == _lent.text(), r.rest().len() < usize::MAX,",
        "n == N - 1 && n < usize::MAX && text.char_at(i) == bytes[i]",
        "Text::bytes(p.cast())", "Text::bytes(if p.read() == 0 { p.cast() } else { p.add(1).cast() })"),
    ("velc-avl", "order", "compare"): (
        "requires self.takes(a), self.takes(b), cell.valid(x), cell.key.value() == b,\n"
        "        ensures self.total() ==> (r > 0 <==> self.rank(a) > self.rank(b)) && (r == 0 <==> self.rank(a) == self.rank(b)),",
        "(r > 0) == (a > b) && (r == 0) == (a == b)",
        "(self.0)(a.cast(), b.cast())", "(self.0)(b.cast(), a.cast())"),
    ("velc-alloc", "memory", "copy"): (
        "requires\n"
        "        source.provenance() == from@.provenance, old(target).provenance() == to@.provenance,\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] source.has(from@.addr + i),\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] old(target).has(to@.addr + i),\n"
        "    ensures\n"
        "        final(target).provenance() == old(target).provenance(),\n"
        "        forall|a: int| #[trigger] final(target).has(a) <==> old(target).has(a),\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] final(target).byte(to@.addr + i) == source.byte(from@.addr + i),",
        "i >= n || to[k + i] == from[j + i]",
        "ptr::copy_nonoverlapping(from, to, n)", "ptr::copy_nonoverlapping(from, to, n.saturating_sub(1))"),
    ("velc-alloc", "memory", "zero"): (
        "requires\n"
        "        old(bytes).provenance() == p@.provenance,\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] old(bytes).has(p@.addr + i),\n"
        "    ensures\n"
        "        final(bytes).provenance() == old(bytes).provenance(),\n"
        "        forall|a: int| #[trigger] final(bytes).has(a) <==> old(bytes).has(a),\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] final(bytes).byte(p@.addr + i) == Some(0u8),",
        "i >= n || bytes[k + i] == 0", "p.write_bytes(0, n)", "p.write_bytes(1, n)"),
    ("velc-lock", "locked", "open"): (
        "requires key.opens(&self.lock),\n        ensures r.state().good(),", "loan.state_mut().0 % 2 == 0",
        "&mut *self.inside.0.get()", "self.inside.0.get().write_bytes(1, 1); &mut *self.inside.0.get()"),
    ("velc-lock", "locked", "open_alone"): (
        "requires sample.unthreaded(),\n        ensures r.state().good(),", "loan.state_mut().0 % 2 == 0",
        "&mut *self.inside.0.get()", "self.inside.0.get().write_bytes(1, 1); &mut *self.inside.0.get()"),
}

HELPERS = {
    ("velc-search", "array"): ("room items base width spot steady equal takes sized content lendable",
                              "9c0c31d47b6e5128a707b63c77541a06234bcf963ed3d0f5aaab8b6a3132ffb5"),
    ("velc-search", "table"): ("at text seated", "50d8b4abef5ca0ef10f9e421e831f13eac5cfb8fda3ac79373029dc289f829ac"),
    ("velc-avl", "order"): ("total rank takes", "e0e46b326010e8579d663683581258de0dfcd1b0f72b6247630b29856b1ec4fe"),
    ("velc-avl", "tree"): ("valid", "ea222793a4d5a2f55e0d44a12f4d67511ab72fdd7e8ee31ca86d880b661209e9"),
    ("velc-alloc", "memory"): ("provenance has byte", "d437a956e90911b043a07688a08f546dd11e443c11f438d24b699a75fdef0683"),
    ("velc-lock", "locked"): ("good state", "b029f819d92c85a595a622d330d12980b8a41c87507101e36858fed8c2693b2e"),
}
