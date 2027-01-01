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

The first-ranked standalone gap, `Extent::element`, was not adopted. The
pinned verifier has no specification for the existing `ptr::add`
(53160924970). A verified `with_addr` calculation changed the x86-64 and
AArch64 objects (53161205720, 53161249254). Neither is proof credit for
shipped `Extent::element`, so that code was left unchanged.

The first errno AArch64 trial (53162159711) stopped before proof because
the record-size constant was outside `verus!`. The corrected trial proved
on AArch64 (53162395543); x86-64 verification and all core profile object
comparisons passed (53162155847).

With the shared offset definition, both native proofs (53164472189,
53164486370) accepted and refused the offset-only control (53164478756,
53164493208). The focused native object pairs matched step 119 (`cace5e9a`) for
selected units; they did not compare the AArch64 runtime, thread object,
and packaged libraries to the pre-step base. The assembly checks passed (53164561195, 53164566653, 53166138711). Each CPU
passed 1,000 `own_errno_word` cases and noticed both native wrong versions
(53164575165, 53166138711). Plain Cargo and negative checks passed
(53164567008, 53164570743).

The proof map frees ten names on each CPU: `__errno_location`,
`fpathconf`, `pathconf`, `sem_init`, and the six wide integer conversions.
On Arm the four thread identity and cleanup rows gain partial credit for
the record projection alone. No complete result or termination verdict
changes, and the cleanup field accesses and callback remain unproved.

The step-120 review split the address predicate from the existing access
permission and checked the shared field offset independently. In-memory
comparison against `54353262` found no safety, result, or termination
category changes. Both CPUs passed native verification and object pairs
for core, threads and stdio (53179745233, 53179748805), and rejected changing
the shared offset to 48 at the `Thread` layout assertion (53179806106,
53180211107). The exact trusted-leaves bridges (53179741365) rejected both
wrong versions independently on each CPU. Native errno and stdio contracts
passed (53180211107, 53180215312).

## Whole-product comparison against `ce529cd2`

The reviewed landing code (`43f51d0d`, unchanged by the prose follow-up
`56320bb7`) does **not** preserve AArch64 bytes. The native comparison
[53186978287](https://github.com/mkusaka/velc/actions/runs/53186978287)
checks all 112 unit object paths, 13 packaged object/library paths, and
all 2,801 members of the changed archive. Its log lists each changed
function with instruction counts, byte sizes and section-relative
instruction diffs, including all 625 sized symbols with changed bytes in
`libc.so`. The shared-object list includes link-layout displacement changes.

| Unit | Function | Instructions before → after |
| --- | --- | ---: |
| `runtime.o` | `runtime::init_tls` | 233 → 234 |
| `runtime.o` | `runtime::loaded::enter` | 77 → 78 |
| `runtime.o` | `__tls_get_addr` | 86 → 86 |
| `runtime.o` | `__velc_after_fork` | 53 → 54 |
| `runtime.o` | `__velc_tls_address` | 62 → 62 |
| `runtime.o` | `__velc_tlsdesc_create` | 67 → 67 |
| `runtime.o` | `__velc_tsd_slots` | 9 → 7 |
| `thread.o` | `velc_thread_unit::create` | 353 → 355 |

`runtime.o` grew from 44,016 to 44,024 bytes and `thread.o` from 28,488 to
28,504. The changed `libc.a` and `libc.so` kept their sizes (3,490,736 and
1,309,008 bytes). `__velc_tsd_slots` tests the low bits of TP directly
instead of first subtracting `0xa50`, but four other routines grew. Keep
neither that isolated win nor the regressions: restore the shared
`wrapping_sub` under E16 so all inlined consumers use the old operation.
The errno field offset arithmetic and `thread_record` adapter still verify.

On x86-64, the native rustc comparison found no differing paths: 222
object/archive/DSO paths in each of default, SSE2, AVX2 and direct, and
assembly checks passed (53186982609). The unrepaired step-120 AArch64
bytes had passed the existing assembly checks too (53185943890); those
checks were not a substitute for the whole-product comparison.

With E16, all 112 AArch64 unit objects and 13 packaged paths, including
`runtime.o`, `thread.o`, `libc.a` and `libc.so`, matched `ce529cd2` byte for byte.
Assembly checks passed on the restored artifacts (53188388861). Core,
runtime, thread and stdio passed native Verus and rustc object parity;
`own_errno_word` passed 1,000 cases and refused all three wrong versions.
Subtracting 2,636 instead of 2,640 failed the address comparison against
the independent linked C entry (53189008660). The trusted-leaf bridges
passed on both CPUs and refused the separate wrong errno operand and
wrong register model (53189017370). The proof-map comparison found no
verdict changes across all 3,314 target rows; 863 AArch64 rows now name E16.
Plain Cargo passed (53188397546), as did the global negative controls
with disposable preview pins (53189013311).
