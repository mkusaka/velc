"""Value models for the shipped byte load and the three little-endian XOR loads."""
import hashlib
import re

FRAME = "a == a_before && b == b_before"
ROWS = {
    ("velc-mem", "compare", "observed"): (
        "requires p < c.n, (c.mem@.readable())((if left { c.d() } else { c.s() }) + p),\n"
        "        (if left { c.d() } else { c.s() }) + p <= usize::MAX,\n"
        "    ensures v == (c.image())((if left { c.d() } else { c.s() }) + p).bits,",
        FRAME + " && r == if left || same { a_before[p] } else { b_before[p] }",
        "raw::byte(a.add(p))", "raw::byte(a.add(p)) ^ 1"),
}
CLOBBER = {
    ("velc-mem", "compare", "observed"):
        "{ let at = a.add(p); at.cast_mut().write(at.read() ^ 1); raw::byte(at) }",
}
for width in (2, 4, 8):
    word = f"u{8*width}"
    op = f"raw::odd{width}(c.dst.add(p), c.src.add(p))"
    row = ("velc-mem", "compare", f"odd{width}")
    ROWS[row] = (
        f"requires c.compares(), p + {width} <= c.n\n"
        f"    ensures forall |j: {word}| j < {width} ==> (#[trigger] eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0))",
        FRAME + " && ((x >> (8 * j)) & 0xff == 0) == (same || a_before[p + j] == b_before[p + j])",
        op, f"{op} ^ 1",
    )
    CLOBBER[row] = f"{{ let at = c.dst.add(p); at.write(at.read() ^ 1); {op} }}"

RAW_SHA = {
    "raw": (
        "b95c8484255cf08f9dbc7e608fcc519023fb4b744886006a6f15dd967d6a330e",
        "ee4cfdaa3dd90f9117ddb199f4115df8e0b4d9d3b689a6cf6cb8f25f2eaa62a2",
    ),
    "raw_aarch64": (
        "65513b0410cef9d1f6c1104afeb48da067d7eb476948bd969751bc581343e22b",
        "ef1e4c767c53da9d45da278dd8ef88d78b16759e865275a8e4649fdc8c0e1545",
    ),
}


def raw_parts(text, module):
    patterns = (r"(?ms)^pub\(super\) unsafe fn byte\(.*?^\}", r"(?ms)^macro_rules! odd \{.*?^odd!\(odd8,.*?\);")
    fragments = [re.findall(pattern, text) for pattern in patterns]
    if any(len(matches) != 1 for matches in fragments):
        raise SystemExit(f"{module}: expected the scalar byte and word loads")
    parts = [matches[0] for matches in fragments]
    if tuple(hashlib.sha256(part.encode()).hexdigest() for part in parts) != RAW_SHA[module]:
        raise SystemExit(f"{module}: scalar assembly model needs review")
    return parts


def model(text, module, wrong):
    byte, words = raw_parts(text, module)
    flip = " ^ 1" if wrong == "observed" else ""
    text = text.replace(byte, f"pub(super) unsafe fn byte(p: *const u8) -> u8 {{ unsafe {{ p.read(){flip} }} }}")
    made = []
    for width in (2, 4, 8):
        name, ty = f"odd{width}", f"u{8*width}"
        flip = " ^ 1" if wrong == name else ""
        made.append(f"pub(super) unsafe fn {name}(a: *const u8, b: *const u8) -> {ty} {{ "
                    f"unsafe {{ a.cast::<{ty}>().read_unaligned() ^ b.cast::<{ty}>().read_unaligned(){flip} }} }}")
    return text.replace(words, "\n".join(made))
