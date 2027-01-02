# 0231: Verify the bounded wide-length entry

**2027-01-02 · Adopted**

`wcsnlen` is tied for the next eligible one-body safety gain after V6:
one public name and two target rows. It now passes the actual pointer
and bound with the borrowed initialized words into the existing checked
scan, instead of manufacturing the loan in ordinary Rust. At a zero
bound the view may be empty and the scan must not read the pointer.
There is no new premise: I14 and U3 describe the caller loan and its
erasure, O2 covers scalar addressing, and I16/V5 cover the Arm mask.
The entry does not claim a C result or termination upgrade.

The wrong version passes `ptr(s, 1)` to the real scan with the original
loan, which must fail the scan's precondition. The native wide matrix
also checks 262 cases: nonterminated views ending at a guard page,
early terminators at different alignments, a maximum bound, and null
and protected addresses at zero bound. Check the entire product against
the repaired step base `6482e8c6` on both CPUs, and link the matrix
against the actual static library and owned shared library and pinned
musl. The initial step merge (`bf504b9b`) had conflict markers in the
contract table; the original native trial (53217247320) does not
qualify that gate. The repaired base retains the Arm-only quiet-mask
receipt and the padding receipt.

Against `6482e8c6`, the first rerun matched all 112 Arm unit and 13
packaged paths and 222 paths in every x86-64 profile; assembly passed on
both (53217715480). The x86-64 guard matrix, proof/parity and wrong
operand passed. The later boundary gate refused the unlisted linker
exemption: register `wcsnlen` for the same reviewed `no_mangle` scope
as `wcslen`, without exempting its body. On Arm the musl link needed
its compiler's binary128 helpers; link the oracle with libgcc as the
existing Arm memory/string harness does. With that link both CPUs
matched the static and owned PIE matrix (53219663400), and x86-64
passed the full focused run, including Cargo and global negatives.
Arm stopped at control selection, not proof: the wrong operand was
listed under x86-64. Moving it to the common list passed the Arm proof,
Verus/rustc parity, and shifted-operand refusal (53223557026). The map
adds only the two `wcsnlen` safety rows; result and termination verdicts
are unchanged.
