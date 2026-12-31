"""Reviewed executable projections for search, allocation and lock leaves."""

ROWS = {
    ("velc-search", "array", "store"): (
        "requires\n"
        "            old(a).items().len() < old(a).room(), at == old(a).spot(old(a).items().len() as int),\n"
        "            self.sized(old(a).width()),\n"
        "        ensures\n"
        "            final(a).items() == old(a).items().push(self.content()), final(a).room() == old(a).room(),\n"
        "            final(a).base() == old(a).base(), final(a).width() == old(a).width(),",
        "a.base == base && a.width == width && external == external_before "
        "&& items[i] == if (k..k + width).contains(&i) { "
        "if shared { old[j + i - k] } else { external_before[j + i - k] } "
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
    ("velc-search", "table", "zeroed"): (
        "requires 0 < n, n * 16 <= isize::MAX,\n"
        "    ensures r.0@.addr != 0 ==> r.1@ is Some && {\n"
        "        let block = r.1@->0;\n"
        "        &&& block.owns(r.0, n as int) && block.filled(n as int)\n"
        "        &&& forall|i: int| 0 <= i < n ==> !named((#[trigger] block.items[i]).value())\n    },",
        "seen == (n, 16) && r == expected && entry.key == want && entry.data == want.cast()",
        "calloc(n, 16)", "calloc(n, 8)"),
    ("velc-search", "table", "key"): (
        "requires _lent.at() == p,\n    ensures r.rest() == _lent.text(), r.rest().len() < usize::MAX,",
        "n == N - 1 && n < usize::MAX && text.char_at(i) == before[i] && bytes == before",
        "Text::bytes(p.cast())", "Text::bytes(if p.read() == 0 { p.cast() } else { p.add(1).cast() })"),
    ("velc-alloc", "memory", "copy"): (
        "requires\n"
        "        source.provenance() == from@.provenance, old(target).provenance() == to@.provenance,\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] source.has(from@.addr + i),\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] old(target).has(to@.addr + i),\n"
        "    ensures\n"
        "        final(target).provenance() == old(target).provenance(),\n"
        "        forall|a: int| #[trigger] final(target).has(a) <==> old(target).has(a),\n"
        "        forall|i: int| 0 <= i < n ==> #[trigger] final(target).byte(to@.addr + i) == source.byte(from@.addr + i),",
        "(i >= n || to[k + i] == from_before[j + i]) && from == from_before",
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
        "requires key.opens(&self.lock), key.slot_ready(),\n        ensures r.state().good(),", "loan.state_mut().0 % 2 == 0",
        "&mut *self.inside.0.get()", "self.inside.0.get().write_bytes(1, 1); &mut *self.inside.0.get()"),
    ("velc-lock", "locked", "open_alone"): (
        "requires sample.unthreaded(),\n        ensures r.state().good(),", "loan.state_mut().0 % 2 == 0",
        "&mut *self.inside.0.get()", "self.inside.0.get().write_bytes(1, 1); &mut *self.inside.0.get()"),
}

# Mutate the input before using it so a post-call oracle would see the new value.
CLOBBER = {
    ("velc-alloc", "memory", "copy"):
        "{ if n > 0 { from.write(from.read() ^ 1); } ptr::copy_nonoverlapping(from, to, n) }",
    ("velc-search", "table", "key"):
        "{ if p.read() != 0 { p.write(if p.read() == 1 { 2 } else { 1 }); } Text::bytes(p.cast()) }",
    ("velc-search", "array", "store"):
        "{ let key = self.key.cast::<u8>().cast_mut(); key.write(key.read() ^ 1); core::ptr::copy(key, at, a.width) }",
}

HELPERS = {
    ("velc-search", "array"): ("room items base width spot steady equal takes sized content lendable",
                              "9c0c31d47b6e5128a707b63c77541a06234bcf963ed3d0f5aaab8b6a3132ffb5"),
    ("velc-search", "table"): ("at text seated named", "3a1174daf987cfed8abd6915c84d5644c4d9da77b50b09be26f3c7f897d54ed1"),
    ("velc-base", "heap"): ("owns filled", "0f89f7edf87e6f0f6601d4cbd30323d4e0f887d1045e4d715d7625bc42189074"),
    ("velc-alloc", "memory"): ("provenance has byte", "d437a956e90911b043a07688a08f546dd11e443c11f438d24b699a75fdef0683"),
    ("velc-lock", "locked"): ("good state", "b029f819d92c85a595a622d330d12980b8a41c87507101e36858fed8c2693b2e"),
}
