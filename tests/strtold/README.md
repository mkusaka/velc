# Binary80 decimal and hexadecimal conversion

Native x86-64 System V strtold and strtold_l return an actual binary80
in ST0 (public strong FUNC; __strtold_l is the musl-compatible weak
co-address alias). No binary64 cast is involved. The locale argument
uses the built-in C, POSIX and C.UTF-8 conventions; no user locale
radix tables are claimed. Symbols are exported by the static archive
and the separate freestanding interpreter, not the hosted primitives.

Both numeric policies use the same bounded lexical scanner. Exact
small integers take the proved signed-bit construction; compact
ordinary decimals and hex use the existing integer-rational core,
and wide decimal inputs read their significant digits directly from the
incoming C slice. The wide path builds one 2,054-cell base-10^9
dyadic coefficient in place (8,216 bytes of digit storage), compares
the operand as digit streams, and checks both endpoints of any estimated
quotient bracket before trusting it. Slow frames do not nest large
copies. It has no scratch allocator, therefore no new OOM or allocator
errno disposition. Both policies pass an actual caller-provided 16 KiB
pthread stack between inaccessible guard pages, including 20,000-byte
normal and very tiny decimal conversions and both locale entry points.

Independent gates:
- The default uses explicit staged x87 reference arithmetic, including
  separate guarded prefix/tail operations for hex (one rounding only, unlike
  musl, see ../strtod/hex-once.h), native binary80
  scaling, and pinned deep decimal normalization near capped dyadic
  boundaries. Compare exact result bits, all fenv flags, errno and
  consumed bytes with the pinned x86-64 musl reference.
- The separately compiled exact-IEEE policy does not take the x87
  compatibility stage. A Python exact-rational oracle checks binary80
  result bits in all four modes independently of musl. These are two
  requirements, not interchangeable reference or expected-output paths.

The retained decimal digits bound covers every finite binary80 rounding
threshold: negative dyadic exponents need at most 16,446 factors of
five, with 5^10 < 10^7, plus a 65-bit midpoint coefficient; positive
dyadic powers in range have far fewer digits. This arithmetic explains
why work outside the deeper x87 compatibility policy can compare exact
thresholds in the bounded workspace. Verus checks actual field shape,
carry and exponent packing, prefix/quantum decisions, scaling/quotient
arithmetic and per-cell products; it does not yet fully refine stream
comparison, C lifetime assumptions, assembly/fenv or the empirical
capped-cell choice to musl for all possible inputs. Nonstandard x87
precision-control or unmasked traps are not claimed. Use the native
proof/archive, ABI and fixture gates, not these descriptions alone.

The untouched pinned functional/strtold and functional/sscanf_long
executables are checked. The latter is the upstream 8 MiB binary32
%f case, not a test of %Lf. This addition does not change scanf's
accepted precision families or copy FILE buffers.
