# 0189: Prove the first-stop adapter down to the two native mask leaves

**2027-01-01 · Adopted**

`stop_marks` proves that both actual machine operands are page-local
blocks with initialized borrowed bytes. It passes shared read permissions
for those exact views to the native leaf; no fact is used about lanes
outside either view. I16 is the existing page-read premise. V1/V2 state
which result lanes the unchanged ASIMD/SSE2 instruction sequence marks.
The AArch64 compiler hint remains a separate effect-free O4 boundary.

The x86-64 leaf belongs to the string module. A first trial gave the shared
SSE2 lanes file a dependency on the string view types; the native x86-64
build refused it because stdio also mounts that file (53183468352).
Moving the only first-stop instruction sequence to the string module
keeps the shared lanes independent. Verification and object comparison
passed on AArch64 (53184089168) and on x86-64 (53184085008).

The Verus control passes the first pointer in both operand positions, with
its matching read loans. Verus rejects that legal pair on both targets at
the `stop_marks` postcondition (53190126018, 53190129570). The native check
refused the same substitution in each machine sequence, plus the existing
x86 `pand` to `por` control. On x86-64, 5,608 of 20,000 generated cases
met the load conditions (53190191237); 12,728 did on AArch64 (53190664216).
The controls fail at the scalar comparison of corresponding lanes.

The first Arm assembly run stopped at the source pin (53190187237).
The instruction templates and operands are unchanged. After reviewing the
file split and refreshing the lift's source references, the assembly and
loaded-value mask checks passed (53190664216); the lift does not model
memory access or decode binary instructions. Single-input zero/key masks
and the Arm word-mask boundary are not part of this slice.

The proof map promotes safety for five names on both CPUs: `strcmp`,
`strncmp`, `strcoll`, `strcoll_l` and `__strcoll_l`. No full result or
termination verdict changes. Plain Cargo and global negatives passed
(53190194829, 53190198480). The native x86-64 string and compatibility ELF
comparisons passed in default, SSE2 and AVX2 (53190668398). On AArch64 the
hosted fixture refused to bind `strlen` to the candidate ELF, even with a
renamed library (53190664216, 53191106438). It did not compare results there.
A statically linked SDK probe ran 33,280 owned comparisons of all five
entries, including unequal input alignments and strings ending at a guard
page (53191593503).
