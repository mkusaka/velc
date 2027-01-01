# 0136: Share the scalar representation proof at the complex entries

**2027-01-01 · Adopted**

`conj`, `conjf`, `cproj` and `cprojf` now carry the representation contracts
through both the C entry and the inlined math implementation. All take
values, not pointers. Conjugation preserves the real part and flips the
imaginary sign; the Arm contract admits an unchanged imaginary NaN under
alternate handling. Projection returns positive infinity and a signed
imaginary zero if either component is infinite, and otherwise leaves both
encodings alone. No floating-point status or trap contract is claimed.

The four H1 conversions move to the math crate's representation module and
are shared by core and the complex implementations. Their bodies and
contracts are unchanged; there are no new trusted bodies or caller premises.
The object-pair work job now checks the core and both affected lower crates,
so a call, extra code or a provider change cannot hide in a lower object.
The two layers each have a postcondition-only wrong version per contract.

The first plain object comparisons already matched (Arm 53127358178,
x86-64 53127374107), but the Verus-compiled math crates emitted panic stubs
for the public specs and did not match rustc (53127352356, 53127364266).
The specs use the existing `inline(always)` ghost-spec pattern instead;
the comparison and the proofs remain required.

The corrected proofs and Verus/rustc object checks passed (Arm 53127875847,
x86-64 53127888562). Core, `velc_math` and `velc_c` objects match the
previous group on both targets (53128581390, 53128286386). Assembly checks
passed (53127881416, 53127898756), as did native math and ABI suites
(53128281694, 53127913620). The focused mutants refused all eight new
wrong versions plus the selected earlier controls (53128273455, 53127905499).

Four safety verdicts improve per target and none is lost. The disappearance
of a possible-cycle note is not credited as a termination proof. Results
stay in their previous categories. No alternate-handling hardware test or
timing measurement was run. Revisit if the C ABI or native representation
changes.
