"""Executable projections for trusted CPU probes and byte-search loads."""

ROWS = {
    ("velc-mem", "compare", "key_marks"): (
        "requires left < 16, (c.s() + p - left) % 16 == 0, (c.mem@.readable())(c.s() + p),\n"
        "        c.s() + p <= usize::MAX, (c.s() + p - left) % 4096 <= 4080,\n"
        "    ensures forall |j: int| 0 <= j < 16 && (c.mem@.readable())(c.s() + (p - left) + j) ==>\n"
        "        #[trigger] byte_mark(mask, j) == hit(c, p - left + j, byte)",
        "((mask >> (bits * j)) & ((1u64 << bits) - 1) != 0) == (before[j] == byte) "
        "&& data.0[frame] == before[frame]",
        "let block = c.src.wrapping_add(p).wrapping_sub(left);",
        "let byte = byte ^ 1; let block = c.src.wrapping_add(p).wrapping_sub(left);"),
    ("velc-mem", "compare", "group_absent"): (
        "requires c.reads(c.s()), p + 16 <= c.n,\n    ensures r == absent(c, p as int, p + 16, byte),",
        "r == before[p..p + 16].iter().all(|&x| x != byte) && data[frame] == before[frame]",
        "raw::equal_mask16(c.src.add(p), byte) == 0", "raw::equal_mask16(c.src.add(p), byte) != 0"),
    ("velc-mem", "lib", "identify"): (
        "requires leaf == 0 || leaf == 1 || leaf == 7 && processor().leaves >= 7\n"
        "    ensures leaf == 0 ==> r.0 == processor().leaves,\n"
        "        leaf == 1 ==> r.2 == processor().ecx,\n"
        "        leaf == 7 ==> r.1 == processor().ebx,",
        "match leaf { 0 => r.0 == leaves, 1 => r.2 == ecx, _ => r.1 == ebx }",
        "raw::cpuid(leaf)", "raw::cpuid(0)"),
    ("velc-mem", "lib", "saved_state"): (
        "requires processor().ecx & 0x1c00_0000 == 0x1c00_0000\n    ensures r == processor().xcr0",
        "r == xcr0", "raw::xcr0()", "raw::xcr0() ^ 1"),
}
RAW_SHA = {
    ("velc-mem", "raw", "cpuid"): "f48ce2e96434c851817294fba2a7f73349d105d64195d6a6bb5a6b43c390a9fc",
    ("velc-mem", "raw", "xcr0"): "1f35967f4e7fbd4db93d6a60d08d90dbe580bd5f4ebf24a84ebf9a59e61bdd80",
    ("velc-mem", "raw_aarch64", "equal_mask16"): "180404a51c36e163e74eafec61215929dbc6dc6a39f6a0789aff0b29af7b9eb3",
    ("velc-ffi", "lanes_x86_64", "key_mask"): "85b61084cb68c3cf71894f7f1f4453091071c226d8b00220e41ed8253fa10ef0",
}
ASSEMBLY_TEMPLATE_SHA = "45a9b5eb14c29a7cafa05b083e25a60bfb6a981747e64dae876a48a6595b0cbc"
