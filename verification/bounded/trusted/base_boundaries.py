"""Observable effects of the ranked heap and mapped-byte boundaries."""

ROWS = {
    ("velc-base", "heap", "obtain"): (
        "requires 0 < size,\n"
        "    ensures\n"
        "        r.0@.addr != 0 ==> {\n"
        "            &&& r.0@.addr % ALIGNMENT == 0 && r.0@.addr + size <= usize::MAX\n"
        "            &&& r.1@ is Some && frees((r.1@->0).1, r.0, size as int)\n"
        "            &&& (r.1@->0).0.is_range(r.0@.addr as int, size as int)\n"
        "            &&& (r.1@->0).0.provenance() == r.0@.provenance\n"
        "        },\n"
        "    opens_invariants none\n    no_unwind",
        "forwarded && r == expected && (r.is_null() || r.addr() % ALIGNMENT == 0 && r.addr() <= usize::MAX - size)",
        "request::<T>(size)",
        "{ let (at, right) = request::<T>(size); (if at.is_null() { at } else { at.wrapping_add(1) }, right) }"),
    ("velc-base", "heap", "resize"): (
        "requires\n"
        "        old(block).owns(from, cap),\n"
        "        cap == 0 ==> from@.addr == 0,\n"
        "        0 < width::<T>() && grain::<T>() <= ALIGNMENT,\n"
        "        0 < size && cap * width::<T>() <= size,\n"
        "    ensures\n"
        "        r.0@.addr == 0 ==> *final(block) == *old(block),\n"
        "        r.0@.addr != 0 ==> {\n"
        "            &&& r.0@.addr % ALIGNMENT == 0 && r.0@.addr + size <= usize::MAX + 1\n"
        "            &&& final(block).items.dom() == Set::<int>::range(0, cap)\n"
        "            &&& forall|i: int| 0 <= i < cap ==> (#[trigger] final(block).items[i]).ptr() == place(r.0, i)\n"
        "                && final(block).items[i].opt_value() == old(block).items[i].opt_value()\n"
        "            &&& final(block).right is Some && frees(final(block).right->0, r.0, size as int)\n"
        "            &&& r.1@.is_range(r.0@.addr + cap * width::<T>(), size - cap * width::<T>())\n"
        "            &&& r.1@.provenance() == r.0@.provenance\n"
        "        },\n"
        "    opens_invariants none\n    no_unwind",
        "forwarded && r == expected && if r.is_null() { old.0 == before } else { "
        "r.addr() % ALIGNMENT == 0 && r.addr() <= usize::MAX - (size - 1) "
        "&& (cap == 0 || unsafe { r.add(i).read() } == before[i]) }",
        "(unsafe { realloc(from.cast(), size) }.cast(), Tracked::assume_new())",
        "{ let p = unsafe { realloc(from.cast(), size) }.cast::<T>(); "
        "(if p.is_null() { p } else { p.wrapping_add(1) }, Tracked::assume_new()) }"),
    ("velc-base", "heap", "release"): (
        "requires\n"
        "        frees(right, data, size),\n"
        "        bytes.is_range(data@.addr as int, size),\n"
        "        bytes.provenance() == data@.provenance,\n"
        "    opens_invariants none\n    no_unwind",
        "forwarded && unsafe { FREE_CALLS } == 1",
        "unsafe { entry::free(data.cast(), Tracked(Some(entry::Own { bytes, right }))) }", "let _ = data;"),
    ("velc-base", "vdso", "load"): (
        "requires image.valid(), image.has(at, 1)",
        "r == before[at] && bytes == before",
        "core::ptr::with_exposed_provenance::<u8>(image.base + at).read()",
        "core::ptr::with_exposed_provenance::<u8>(image.base + at).read() ^ 1"),
}

HELPERS = {
    ("velc-base", "heap"): ("frees owns width grain place", "754c01771479e445d793ac78987501c4746eec12bd7fa04f44b18ea103d99187"),
    ("velc-base", "heap/entry"): ("entry_owns", "a1dd1ccff77fa47244bfc7755b1740fbfee93967b2adf3a8dceace58cffd73e4"),
    ("velc-base", "vdso"): ("valid has", "fb8b3591dfc91d2675cb40918d0541b654e849fc6be405974641800ea28199e5"),
}
