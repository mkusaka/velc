"""Bit-level projections of the verified complex-number helpers."""

ROWS = {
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
