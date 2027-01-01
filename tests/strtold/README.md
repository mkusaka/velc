# Binary80 decimal and hexadecimal conversion

Native x86-64 System V strtold and strtold_l return an actual binary80
in ST0 (public strong FUNC; __strtold_l is the musl-compatible weak
co-address alias). No binary64 cast is involved. The locale argument
uses the built-in C, POSIX and C.UTF-8 conventions; no user locale
radix tables are claimed. Symbols are exported by the static archive
and the separate freestanding interpreter, not the hosted primitives.

The default build handles decimal text with its small-number front or the
shared decimal ring of
[record 0173](../../docs/decisions/0173-musl-floating-ring.md). The default
hexadecimal reader supplies a bounded digit window, sticky bit and exponent
to the same native x87 stage used for binary32 and binary64. Narrow
`strtold` returns the native ST0 result directly; wide and scanner callers
use the same stage and transport the binary80 result without narrowing.

The exact-IEEE build uses rational rounding for compact decimal and
hexadecimal inputs. Long or scaled decimal inputs that need its workspace
read the significant digits directly from the caller's view. The wide path builds one 2,054-cell base-10^9
dyadic coefficient in place (8,216 bytes of digit storage), compares
the operand as digit streams, and checks both endpoints of any estimated
quotient bracket before trusting it. Slow frames do not nest large
copies. It has no scratch allocator, therefore no new OOM or allocator
errno disposition.

Both policies pass an actual caller-provided 16 KiB
pthread stack between inaccessible guard pages, including 20,000-byte
normal and very tiny decimal conversions and both locale entry points.

Independent gates:
- The default follows the x87 operations of musl. Compare exact result bits, all fenv flags, errno and
  consumed bytes with the pinned x86-64 musl reference.
- The separately compiled exact-IEEE policy does not take the x87
  compatibility stage. A Python exact-rational oracle checks binary80
  result bits in all four modes independently of musl. These are two
  requirements, not interchangeable reference or expected-output paths.

The retained decimal digits bound covers every finite binary80 rounding
threshold: negative dyadic exponents need at most 16,446 factors of
five, with 5^10 < 10^7, plus a 65-bit midpoint coefficient; positive
dyadic powers in range have far fewer digits. This bound explains
why the exact-IEEE workspace can compare against the rounding thresholds; the
default decimal ring instead follows musl's clipping and scaling. Verus checks actual field shape,
carry and exponent packing, prefix/quantum decisions, scaling/quotient
arithmetic and per-cell products; it does not yet fully refine stream
comparison, C lifetime assumptions, assembly/fenv or the empirical
capped-cell choice to musl for all possible inputs. The default tests compare PC24, PC53 and PC64. The native
[hex range fixture](../strtod/hex-range-traps.sh) also observes unmasked
traps and their order on selected cases; H10 names the native premise,
not a universal trap proof. The default hexadecimal route does not use
the rational exact-quotient theorem. Use the native proof/archive, ABI
and fixture gates, not these descriptions alone.

The untouched pinned functional/strtold and functional/sscanf_long
executables are checked. The latter is the upstream 8 MiB binary32
%f case, not a test of `%Lf`. `make scanf80-parity` covers binary80
scanner items and explicitly links the separate exact-IEEE override.
