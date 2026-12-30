"""Executable projections of the verified lane, class and floating-bit helpers."""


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
        FIRST_FROM.replace("ensures\n       ", "ensures"), scan(16, 1, True), "let rest = (mask & 0xffff)", "let rest = (mask & 0x7fff)"),
    ("velc-alloc", "pool_logic", "route"): (
        "ensures match r {\n        Some(i) => i < 9 && i == class_index(size) && size <= capacity_for(i as int)\n"
        "            && (i > 0 ==> size > capacity_for(i as int - 1)),\n        None => size > 4096,\n    }",
        "match r { Some(i) => i < 9 && Some(i) == expected && size <= (16usize << i) "
        "&& (i == 0 || size > (16usize << (i-1))), None => size > 4096 }",
        "4096 => Some(8)", "4096 => Some(7)"),
    ("velc-alloc", "pool_logic", "bank_index"): (
        "requires hot<count,step<count,(count==32 || count==128)\n"
        "    ensures r<count, r as int==(hot as int+step as int) % count as int",
        "r < count && r == (hot + step) % count", "if x<count{x}else{x-count}", "if x<=count{x}else{x-count}"),
    ("velc-alloc", "pool_logic", "hint_word"): (
        "requires bank<128\n ensures r<256, r%128==bank, (r>=128)==(previous>=128),",
        "r < 256 && r % 128 == bank && (r >= 128) == (previous >= 128)",
        "if previous>=128 {128+bank} else {bank}", "if previous == 128 {128+bank} else {bank}"),
    ("velc-math", "complex", "project80"): (
        "ensures r == if xe&0x7fff==0x7fff && x==0x8000000000000000 ||\n"
        "         ye&0x7fff==0x7fff && y==0x8000000000000000 { 1|(ye&0x8000) }else{0}",
        "r == if (xe & 0x7fff == 0x7fff && x == 1 << 63) || (ye & 0x7fff == 0x7fff && y == 1 << 63) "
        "{ 1 | (ye & 0x8000) } else { 0 }", "{1|(ye&0x8000)}else{0}", "{1|(xe&0x8000)}else{0}"),
}

for width, sign, inf in [(32, "0x80000000", "0x7f800000"), (64, "0x8000000000000000", "0x7ff0000000000000")]:
    ROWS["velc-math", "complex", f"flip{width}"] = (
        f"ensures r%{sign}==x%{sign}, r>>{width-1}==1-(x>>{width-1})",
        f"r % {sign} == x % {sign} && r >> {width-1} == 1 - (x >> {width-1})",
        f"let r=x^{sign};", f"let r=x^{sign}^1;",
    )
    ROWS["velc-math", "complex", f"project{width}"] = (
        f"ensures r==if x%{sign}=={inf} || y%{sign}=={inf}\n          {{({inf}u{width}, y&{sign})}}else{{(x,y)}}",
        f"r == if x % {sign} == {inf} || y % {sign} == {inf} {{ ({inf}, y & {sign}) }} else {{ (x,y) }}",
        f"{{({inf},y&{sign})}}else{{(x,y)}}", f"{{({inf},0)}}else{{(x,y)}}",
    )

HELPERS = {
    ("velc-ffi", "lanes"): ("byte_mark word_mark", "f2b1705589a1fd75652cae8678c0888faf92f60beea57feae7b7a2621fdb53c8"),
    ("velc-ffi", "lanes_x86_64"): ("byte_mark", "c37048a2e8f110a62d3e5498110b4f4a148528524a1e2350e8e1108692ea124c"),
    ("velc-alloc", "pool_logic"): ("capacity_for class_index", "b205c13e46c6a2791940961c23a22dcb274646e4e9bb572cddcf410b3f1d069e"),
}
