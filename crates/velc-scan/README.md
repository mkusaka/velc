# Byte scanf family

One engine reads both terminated strings and FILEs. It follows musl 1.2.6 in
results, errno, order of effects and stream position.

- `item.rs`: a source of bytes, and an item of it with a width, a count and one
  byte of pushback. After an end the item gives no more bytes, but the next
  item reads again.
- `text.rs`: `%c %s %[`, their sets, wide destinations and allocation.
- `real.rs`: floating items of any length. They are rewritten as digits and a
  scale in a fixed buffer, which velc-strtod converts.
- `lib.rs`: format grammar, integers, arguments and entry points. The wide
  scanner of velc-stdio reads its numbers through `__velc_scan_wide_number`.

Verus proves the digit, width, scale, storage and set arithmetic and the
modifier table. Pointers, argument lists, FILE access and the composition of
the scan loop are trusted.

Where musl has undefined behaviour:

- a width above INT_MAX counts as INT_MAX;
- a format that ends after a length modifier ends there.

`tests/aarch64/scan/run.py` compares random calls with musl.
