# Prove the first-stop adapter down to the two native mask leaves

**2027-01-01 · Trial**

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
its matching read loans. The postcondition must reject this legal pair.
Native controls substitute that operand in each machine sequence; the
existing x86 mask-operation control also remains. Single-input zero/key
masks and the Arm word-mask boundary are not part of this slice.
