"""Executable projections of the stdio vector forwarding boundaries."""

TAIL = "    opens_invariants none\n    no_unwind"
ROWS = {
    ("velc-stdio", "buffer", "kernel_read"): (
        "requires old(target).holds(to, to@.addr as int, to@.addr + n),\n"
        "    ensures\n"
        "        final(target).stored(*old(target), to@.addr as int, to@.addr + n),\n"
        "        0 < r.0 <= n ==> final(target).filled(to@.addr as int, to@.addr + r.0)\n"
        "            && final(target).text(to@.addr as int, to@.addr + r.0) == r.1@,\n" + TAIL,
        "recorded == Io::one(fd, at, n) && r == expected && "
        "to[i] == if (k..k + written).contains(&i) { payload[i - k] } else { old[i] }",
        "read(fd, to.cast(), n)", "read(fd, to.cast(), n.saturating_sub(1))"),
    ("velc-stdio", "buffer", "kernel_readv"): (
        "requires\n"
        "        old(one).holds(first, first@.addr as int, first@.addr + n),\n"
        "        old(two).holds(second, second@.addr as int, second@.addr + m),\n"
        "    ensures\n"
        "        final(one).stored(*old(one), first@.addr as int, first@.addr + n),\n"
        "        final(two).stored(*old(two), second@.addr as int, second@.addr + m),\n"
        "        0 < r.0 <= n ==> final(one).filled(first@.addr as int, first@.addr + r.0)\n"
        "            && final(one).text(first@.addr as int, first@.addr + r.0) == r.1@,\n"
        "        n < r.0 <= n + m ==> final(one).filled(first@.addr as int, first@.addr + n)\n"
        "            && final(two).filled(second@.addr as int, second@.addr + (r.0 - n))\n"
        "            && final(one).text(first@.addr as int, first@.addr + n)\n"
        "                + final(two).text(second@.addr as int, second@.addr + (r.0 - n)) == r.1@,\n" + TAIL,
        "recorded == Io::two(fd, first, n, second, m) && r == expected "
        "&& (a[i] == if (k..k + written.min(n)).contains(&i) { payload[i - k] } else { old_a[i] }) "
        "&& (b[i] == if (l..l + written.saturating_sub(n)).contains(&i) { payload[n + i - l] } else { old_b[i] })",
        "readv(fd, vec.as_ptr(), 2)", "readv(fd, vec.as_ptr(), 1)"),
    ("velc-stdio", "buffer", "kernel_writev"): (
        "requires\n"
        "        both || n == 0,\n"
        "        one.holds(first, first@.addr as int, first@.addr + n),\n"
        "        one.filled(first@.addr as int, first@.addr + n),\n"
        "        two.holds(second, second@.addr as int, second@.addr + m),\n"
        "        two.filled(second@.addr as int, second@.addr + m),\n"
        "        offered == one.text(first@.addr as int, first@.addr + n) + two.text(second@.addr as int, second@.addr + m),\n" + TAIL,
        "recorded == (if both { Io::two(fd, first, n, second, m) } else { Io::one(fd, second, m) }) "
        "&& r == expected && a == old_a && b == old_b && "
        "(i >= n + m || offered[i] == if i < n { old_a[k + i] } else { old_b[l + i - n] })",
        "writev(fd, vec.as_ptr().add(skip), 2 - skip as i32)", "writev(fd, vec.as_ptr(), 2)"),
    ("velc-stdio", "reads", "line_byte"): (
        "", "r == if line { i32::from(b'\\n') } else { -1 }", "self.0.line_byte()", "self.0.line_byte() ^ 1"),
}
