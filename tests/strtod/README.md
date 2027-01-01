# Native C/POSIX strtof and strtod: two explicit policies

Linux x86-64 binary32/binary64 input conversion, no heap. The Rust no_std
module supports decimal, hex floats, signed INF/INFINITY, and canonical
NAN with accepted payload syntax; C and C.UTF-8 numeric grammar is the
same for the supported velc locale. Not strtold, generalized numeric
locales, or NaN payload preservation. The parser clamps exponent
magnitudes past 2^32; GNU overlarge input lengths are not tested.

## Deliberate policy boundary

The single policy switch is MUSL_COMPAT, true by default. The optional
separate build --cfg velc_fp_exact_ieee uses rational rounding rather
than pinned C-library quirks. Do not enable the alternate mode when
claiming musl ABI behavior. The default native implementation models
reference-specific exact x87
guard-boundary/cancellation around the first two subnormal intervals,
and matching errno/status conventions. These rules classify numeric
states and thresholds, not fixture strings. Full proofs that they
reproduce all internal musl/x87 cases are not supplied.

Outside default x86-64 binary80, a hexadecimal number is rounded once,
unlike in musl 1.2.6 (M27 in docs/porting/musl-differences.tsv). For
0x1279.5e13638c14da0d939b5d6819020b1e93e23fc159d65eeea03bc32b73a7ep-20
in FE_UPWARD, binary32 0x3b93caf1 is the smallest representable value
above the exact input; musl gives 0x3b93caf2. On such a number the
comparisons give musl another one with the same answer, which it rounds
once (hex-once.h). Overflow of a hexadecimal number sets ERANGE also where musl
leaves errno alone (M105), and so does a result below the smallest normal
number that is not the number itself (M106), and a decimal number that is
rounded up to a power of two there (M107); the same header sets it for musl
where the correction is still active. Default x86-64 binary80 compares
raw values, errno and flags against musl. Policy conflict families include
signed zero from intermediate cancellation, decimal
guard distances near negative subnormal halfway values, and flags set by an
intermediate x87 stage rather than by one exact rounding.

## Reproduction and integration

From the repository root, run `make strtod-parity` after bootstrapping the
pinned toolchain and musl reference. One compiled C caller object is linked independently
with pinned musl, the default velc static modules, and the alternate
velc object. compare.py is the strict default gate: result bits, end
pointer, errno and standard exception flags; no skips, but see hex-once.h. oracle.py is
the independent exact Fraction rounding gate: binary bits, all modes
and both precisions, including signed zero. It is not an errno oracle.
The current corpus covers 167,496 exact default calls against musl,
167,352 IEEE finite results against Fraction, and 65,641 nonhex
finite-normal default operations. It tests the first 64-bit carry in
both radices and signs, whole-word cuts with and without discarded bits,
extreme exponents, NaN syntax, adversarial small perturbations,
a dense ±dyadic guard sweep, numbers of 900 to 1300 digits far below the
smallest float, and strings at page boundaries. The paired
guard thresholds are release-specific conclusions from this corpus,
not guarantees for all future inputs.

Use `crates/velc-strtod/src/standalone.rs` to build the `no_std` conversion
object. It imports `lib.rs` and wires its sibling modules. Link it with its
disclosed dependencies (errno, feraiseexcept, plus compiler
memcpy/memset/strlen). The default policy must be chosen for ABI
integration; register the optional cfg only for independent tests.
VELC_FP_IN_ARCHIVE=1 checks the default archive without injecting
the default helper object. Both paths use actual x86 fenv modes.
Use only source, C fixture, Python oracle/edge generator and check
script for handoff; copy no *.o, *.bin, or synthesized edges.h files.

## Proof boundary

Verus checks actual ASCII digit/space classification, maximal bounded
exponent scanning and saturation, bounded limb multiply-add, both
rounding predicates, compatibility guard-selector bounds and
exception/status helpers. Both configurations require identical
compilation outputs (ordinary Rust versus Verus). The complete
arbitrary-length decimal rational analysis, BigInt operations,
mantissa truncation theorem (only `numbers_fit`: the two numbers stay in
their 72 words), reference-specific x87 quirks,
assembly/C provenance, and native feraiseexcept semantics are
outside the formal proof. No latency or glibc performance claim.
