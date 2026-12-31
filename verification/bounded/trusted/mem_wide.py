"""Digest-bound checks of the wide comparison wrappers."""

ARCH = {"odd16_arm": "aarch64", "read_mask64": "aarch64", "zmm_mask": "x86_64"}
RAW_SHA = {
    "raw_aarch64": {
        "odd16": "17edcaddb8f9b51c958b99a5cfa045a88825b247f23bfbdd45f43e8414d09cdc",
        "odd64": "517d9ff720a25a5ada40486b60d948a3ed864ea424449cd785f98ce7cac36121",
        "equal128": "3b1e5e47a002f4ad1196f8905fbc9051ffec95456e42e0f7ca017a1cabd04145",
    },
    "raw": {
        "zmm_odd64": "926b0c42ec33970061341e9325808ef6bea1ad1e98382eae001f276bfbbe1700",
        "equal128": "d0ac8661eb297b349b02984fc31f1c381435fd25001775a4306ed238de850f0c",
    },
}
FRAME = "a[frame] == a_before[frame] && b[frame] == b_before[frame]"
EQUAL = "(same || a_before[p + j] == b_before[p + j])"
ODD64 = "requires c.compares(), p + 64 <= c.n"

ROWS = {}
CLOBBER = {}
for leaf, clauses, expression, callee in (
    ("odd16_arm", "requires c.compares(), p + 16 <= c.n\n"
                  "    ensures forall |j: int| 0 <= j < 16 ==> (#[trigger] eq(c, p + j) == !byte_mark(x, j))",
     f"(mask >> (4 * j) & 15 == 0) == {EQUAL}", "odd16"),
    ("read_mask64", ODD64 + "\n    ensures odd_bits(c, p as int, bits)",
     f"(mask >> j & 1 == 0) == {EQUAL}", "odd64"),
    ("zmm_mask", ODD64 + ", supported(2)\n    ensures odd_bits(c, p as int, bits)",
     f"(mask >> j & 1 == 0) == {EQUAL}", "zmm_odd64"),
    ("equal_group", "requires c.compares(), p + 128 <= c.n, isa <= 2, supported(isa),\n"
                    "    ensures r ==> forall |i:int| p <= i < p + 128 ==> #[trigger] eq(c, i),",
     f"(!r || {EQUAL})", "equal128"),
):
    row = ("velc-mem", "compare", leaf)
    args = ", isa" if leaf == "equal_group" else ""
    call = f"raw::{callee}(c.dst.add(p), c.src.add(p){args})"
    wrong = f"!{call}" if args else f"{call} ^ 1"
    ROWS[row] = clauses, f"{FRAME} && {expression}", f"unsafe {{ {call} }}", f"unsafe {{ {wrong} }}"
    CLOBBER[row] = ("unsafe { let at = c.dst.add(p); at.write(at.read() ^ 1); "
                    f"raw::{callee}(at, c.src.add(p){args}) }}")
