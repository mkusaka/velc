"""Executable projections for trusted CPU probes and byte-search loads."""

ROWS = {
    ("velc-mem", "compare", "key_marks"): (
        "requires left < 16, (c.s() + p - left) % 16 == 0, (c.mem@.readable())(c.s() + p),\n"
        "        left <= c.s() + p <= usize::MAX, (c.s() + p - left) % 4096 <= 4080,\n"
        "    ensures forall |j: int| 0 <= j < 16 && (c.mem@.readable())(c.s() + (p - left) + j) ==>\n"
        "        #[trigger] byte_mark(mask, j) == hit(c, p - left + j, byte)",
        "((mask >> (bits * j)) & ((1u64 << bits) - 1) != 0) == (before[j] == byte) "
        "&& data.0[frame] == before[frame]",
        "let block = search_block(c.src, p, left);",
        "let byte = byte ^ 1; let block = search_block(c.src, p, left);"),
    ("velc-mem", "compare", "group_absent"): (
        "requires c.reads(c.s()), p + 16 <= c.n,\n    ensures r == absent(c, p as int, p + 16, byte),",
        "r == before[p..p + 16].iter().all(|&x| x != byte) && data[frame] == before[frame]",
        "\n    mask == 0", "\n    mask != 0"),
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
PROJECTIONS = {("velc-mem", "compare", name) for name in ("key_marks", "group_absent")}
# Reviewed source fingerprint of the read-only witness projections.
WITNESS_SPEC_SHA = "7ac39ce2e2851710308eaea9ad49e839d897defaec6be939dc80749acb316e10"

RAW_SHA = {
    ("velc-mem", "raw", "cpuid"): "f48ce2e96434c851817294fba2a7f73349d105d64195d6a6bb5a6b43c390a9fc",
    ("velc-mem", "raw", "xcr0"): "1f35967f4e7fbd4db93d6a60d08d90dbe580bd5f4ebf24a84ebf9a59e61bdd80",
}
TEMPLATE_SHA = {
    ("velc-mem", "raw_aarch64", "mask_key_bytes"): "109816d73edbeebb90dc5430698d53ed2f6a72821633edd859cb38cd41a64f39",
    ("velc-ffi", "lanes_x86_64", "key_mask_body"): "39ae4f30935b99f557cd533b21e41bbcadc5cae73456aa91e966a51855533380",
}
