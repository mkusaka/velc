"""Projections of verified lane scans that rely on integer bit specifications."""


def scan(width, bits, left=False):
    at = "left + r" if left else "r"
    limit = f"{width} - left" if left else str(width)
    before = "j < left || j >= left + r" if left else "j >= r"
    mask = (1 << bits) - 1
    return (f"r <= {limit} && (r == {limit} || (mask >> ({bits} * ({at})) & {mask}) != 0) && "
            f"({before} || (mask >> ({bits} * j) & {mask}) == 0)")


FIRST_BYTES = "ensures\n        r <= 16, r < 16 ==> byte_mark(mask, r as int),\n        forall|j: int| 0 <= j < r ==> !#[trigger] byte_mark(mask, j),"
FIRST_FROM = ("requires left < 16,\n    ensures\n"
              "        r <= 16 - left, r < 16 - left ==> byte_mark(mask, left + r),\n"
              "        forall|j: int| left <= j < left + r ==> !#[trigger] byte_mark(mask, j),")
ROWS = {
    ("velc-ffi", "lanes", "first_byte"): (
        FIRST_BYTES, scan(16, 4), "(mask.trailing_zeros() / 4) as usize", "(mask.trailing_zeros() / 8) as usize"),
    ("velc-ffi", "lanes", "first_or_end"): (
        FIRST_BYTES, scan(16, 4), "(mask.trailing_zeros() / 4) as usize", "(mask.trailing_zeros() / 8) as usize"),
    ("velc-ffi", "lanes", "first_byte_from"): (
        FIRST_FROM, scan(16, 4, True), "let rest = mask >> (4 * left);", "let rest = mask >> left;"),
    ("velc-ffi", "lanes", "first_word"): (
        "ensures\n        r <= 4, r < 4 ==> word_mark(mask, r as int),\n"
        "        forall|j: int| 0 <= j < r ==> !#[trigger] word_mark(mask, j),",
        scan(4, 16), "(mask.trailing_zeros() / 16) as usize", "(mask.trailing_zeros() / 32) as usize"),
    ("velc-ffi", "lanes", "first_word_from"): (
        "requires left < 4,\n    ensures\n        r <= 4 - left, r < 4 - left ==> word_mark(mask, left + r),\n"
        "        forall|j: int| left <= j < left + r ==> !#[trigger] word_mark(mask, j),",
        scan(4, 16, True), "let rest = mask >> (16 * left);", "let rest = mask >> left;"),
    ("velc-ffi", "lanes_x86_64", "first_byte"): (
        FIRST_BYTES.replace("ensures\n       ", "ensures"), scan(16, 1), "return 16;", "return 15;"),
    ("velc-ffi", "lanes_x86_64", "first_byte_from"): (
        FIRST_FROM.replace("ensures\n       ", "ensures"), scan(16, 1, True),
        "let rest = (mask & 0xffff)", "let rest = (mask & 0x7fff)"),
}
HELPERS = {
    ("velc-ffi", "lanes"): ("byte_mark word_mark", "f2b1705589a1fd75652cae8678c0888faf92f60beea57feae7b7a2621fdb53c8"),
    ("velc-ffi", "lanes_x86_64"): ("byte_mark", "c37048a2e8f110a62d3e5498110b4f4a148528524a1e2350e8e1108692ea124c"),
}
