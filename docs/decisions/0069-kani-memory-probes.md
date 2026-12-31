# 0069: Check the CPU and aligned-byte probe wrappers

**2026-12-31 · Adopted**

Run the shipped Rust wrappers in Kani with memory and initialization
checks on. Substitute only the digest-bound ISA routines in the staged
files. Keep native `core/aligned_key` and `core/group_without` as separate
function-level property tests, not proof of an instruction or every lane.

| Body | Exact domain | Executable contract and wrong body |
|---|---|---|
| `key_marks` (both CPUs) | Aligned initialized 16-byte object; source starts at any byte and `p` is any later in-object offset, including zero. All keys, lanes and frame indices. | Mask agrees with the pre-call byte; source is unchanged. Change the queried key. |
| `group_absent` (AArch64) | Initialized 18-byte object, window offset 0–2, any key and frame index | True exactly when the window lacks the key, with unchanged source. Reverse the zero test. |
| `identify` (x86-64 dispatcher) | Every u32 tuple for modeled leaf count and the feature words; leaf 0, 1, or 7 if the count is at least 7 | Extract the promised word for that leaf. Always query leaf 0. |
| `saved_state` (x86-64 dispatcher) | Any u64 XCR0 under modeled leaf-1 features satisfying XSAVE/OSXSAVE/AVX | Return the modeled state. Flip one bit. |

The mask fixtures use unwind 17; probes have no explicit unwind limit.
Beyond the wrong wrapper for each check, flip the staged model output and
require the same named failure with the wrapper unchanged. The aligned
case uses one live allocation and does not model reads before an object,
page faults, or ownership of an adjacent object. The CPU probes do not
establish truth of hardware feature values or support on arbitrary CPUs.
No loop needs abstraction beyond the fixed mask width.

Replay using `mem-probes` on the trusted-leaf workflow, or `python3
verification/bounded/trusted/check.py --suite mem-probes` with pinned
Kani and vstd. Existing core, stdio and owner routes stay unchanged.
