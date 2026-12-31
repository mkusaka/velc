"""Executable projections for the five trusted fill and copy wrappers."""

SPAN = "c.dst == dst && c.src == src && c.n == n"
FILL = "c.dst == dst && c.src.is_null() && c.n == n"
KEPT = "b[i] == old_b[i]"
COPIED = "a[i] == if (d + off..d + off + k).contains(&i) { " \
         "if separate { old_b[s + i - d] } else { old_a[s + i - d] } } else { old_a[i] }"
UNCHANGED_SPAN = "    ensures\n        final(c).same(*old(c)),\n"
ROWS = {
    ("velc-mem", "fill", "pair"): (
        "requires old(c).writes(old(c).d()), off + k <= old(c).n, allowed(w), w <= k <= 2*w,\n" + UNCHANGED_SPAN
        + "        final(c).image() == painted(old(c).image(), old(c).d(), off as int, off + k, b),",
        FILL + " && data[i] == if (d + off..d + off + k).contains(&i) { b } else { before[i] }",
        "raw::set_pair(c.dst.add(off), k, w, b)", "raw::set_pair(c.dst.add(off), k, w, b ^ 1)"),
    ("velc-mem", "fill", "fill_rep"): (
        "requires old(c).writes(old(c).d()), old(c).n > 128,\n" + UNCHANGED_SPAN
        + "        final(c).image() == painted(old(c).image(), old(c).d(), 0, old(c).n as int, b),",
        FILL + " && data[i] == if (d..d + n).contains(&i) { b } else { before[i] }",
        "raw::set_rep(c.dst, c.n, b)", "raw::set_rep(c.dst, c.n - 1, b)"),
    ("velc-mem", "transfer", "pair"): (
        "requires old(c).copies(),\n        off + k <= old(c).n, allowed(w), w <= k <= 2*w,\n" + UNCHANGED_SPAN
        + "        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),off as int,off + k),",
        f"{SPAN} && {KEPT} && {COPIED}",
        "raw::copy_pair(c.dst.add(off), c.src.add(off), k, w)",
        "{ let at = c.src.add(off); at.cast_mut().write(at.read() ^ 1); raw::copy_pair(c.dst.add(off), at, k, w) }"),
    ("velc-mem", "transfer", "fixed"): (
        "requires old(c).copies(), off + 128 <= old(c).n, isa <= 2, supported(isa),\n" + UNCHANGED_SPAN
        + "        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),off as int,off + 128)",
        f"{SPAN} && {KEPT} && {COPIED}",
        "raw::copy128(c.dst.add(off), c.src.add(off), isa)",
        "{ let at = c.src.add(off); at.cast_mut().write(at.read() ^ 1); raw::copy128(c.dst.add(off), at, isa) }"),
    ("velc-mem", "transfer", "disjoint_rep"): (
        "requires old(c).copies(),\n        old(c).n > 128,\n"
        "        old(c).d() + old(c).n <= old(c).s() || old(c).s() + old(c).n <= old(c).d(),\n" + UNCHANGED_SPAN
        + "        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),0,old(c).n as int),",
        f"{SPAN} && {KEPT} && a[i] == if (d..d + n).contains(&i) {{ old_b[s + i - d] }} else {{ old_a[i] }}",
        "raw::copy_rep(c.dst, c.src, c.n)", "raw::copy_rep(c.dst, c.src, c.n - 1)"),
}
CLOBBER = {
    ("velc-mem", "transfer", "disjoint_rep"):
        "{ c.src.cast_mut().write(c.src.read() ^ 1); raw::copy_rep(c.dst, c.src, c.n) }",
}
RAW_ARGS = {
    "copy_pair": "dst, src, len, width", "copy_rep": "dst, src, n", "copy128": "dst, src",
    "set_pair": "dst, len, width, value", "set_rep": "dst, n, value",
}
RAW_SHA = {
    "raw": {
        "copy_pair": "d41eae159580ac94a10e9c8aff31c44ec27d5c55576dcbda70f7e1bb0f4aa0ec",
        "copy_rep": "489de2dff70c71f62a9544920971b040424bf4dac0780d7107dd1fc60f6a75f2",
        "copy128": "7424aeee18d5e0fd249fe9292f78f1de7ca220424496d70a0778ee5da243af34",
        "set_pair": "317829a318652646ba581e6cedcc0baeb550f13f9adb55ee74d39078ae939200",
        "set_rep": "1194cb045c1c16cc4a2536348f8795569394afd9773b06326fa7fd67b002233c",
    },
    "raw_aarch64": {
        "copy_pair": "a5aa0e43e0a5aa4d69dcd8428bbc0e9d2a13e820fb0a640b9109170bfe042322",
        "copy_rep": "1b109f8719977cb4a5a80acce055b9512c702a25492a3b8d6752554dbd5f973a",
        "copy128": "63f10e6c701b33f8b9b8e14a220de0fc76e3b45d83d9c2efa72eb3607575c6c7",
        "set_pair": "6b4fd7d4a4e66e7dbe409f49cdf3bdc5c822c9c578239fb7cd39dbc56f5c9d66",
        "set_rep": "e792015e4281a39e8963152b97ea67fd0e0d9390aa6f44e070a4fe128cc9946b",
    },
}
