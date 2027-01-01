# 0156: Verify the errno address from the installed thread record

**2027-01-01 · Adopted**

The remaining `errno_pointer` proof starts at the installed TLS record, not
at a fresh permission from C. Keep the original thread pointer reads and
prove the address calculation, including provenance and the byte-52
field. On AArch64, use a narrow Rust operation contract (E16) for the
original wrapping subtraction from TPIDR_EL0 to the start of the record. The shared `ERRNO_OFFSET` is tied at compile time to
`offset_of!(Thread, errno)` on both targets, independently of the ABI
assertion for byte 52.

E14 supplies the meaning of AArch64 TPIDR_EL0 and E13/E15 apply to the
x86-64 FS:0 load. E16 adds only the address and provenance effect of one
wrapping byte-pointer subtraction with no address wrap. The leaf relations, `errno_pointer` and the linked `__errno_location`
contract identify only the calling thread's field. They say nothing about
initialization, concurrent access or permission. The separate `Mine` and
raw store boundaries retain their memory premise (A9); an address proof
does not establish it. The wrong version changes only the address
operand to select the adjacent word, so no proof-only result can hide it.
The native contract check also compares the address with the actual TLS
record and checks separate threads and the C entry.

**Checked.** Both CPUs proved the address and refused an offset of 48 at the
`Thread` layout assertion (53179806106, 53180211107); the bounded model of
the registers refused a wrong operand and a wrong register model
(53189017370). Each CPU passed 1,000 `own_errno_word` cases: AArch64 in
53189008660, where all three wrong versions were noticed, one of them the
subtraction that only AArch64 has; x86-64 in 53180215312, with its two
wrong versions noticed on an earlier slice (53164575165). Ten names per CPU gain a safety
verdict; no result or termination verdict changed.

**What the first form cost.** It replaced the wrapping subtraction by
checked address arithmetic. Compared with `ce529cd2` (53186978287), the
compiler folded it differently in eight AArch64 functions:
`__velc_tsd_slots` went from 9 to 7 instructions, `init_tls`, `enter` and
`__velc_after_fork` grew by one and `create` by two. Earlier comparisons
looked only at chosen units against a later base and missed it. With E16
all 112 AArch64 objects and 13 packaged files are equal to `ce529cd2`
byte for byte (53188388861), and so are 222 paths in each of four x86-64
profiles (53186982609).

**Refused.** `Extent::element` was not taken here: the verifier has no
specification for `ptr::add` (53160924970), and `with_addr` changed the
objects on both CPUs (53161205720, 53161249254).

**Would change it.** A specification of `wrapping_sub` in the pinned
verifier would remove E16.
