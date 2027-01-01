# Pending: Check the public string copy and append frames

**2027-01-01 · Trial**

State the result and frame where `strcat`, `strncat`, `strlcpy`, and
`strlcat` actually enter from C; no entry fabricates caller loans. `strncat`
needs only the source prefix it can read. The size-limited interfaces need
no writable bytes at zero capacity. `strlcat` writes nothing when it finds
no NUL within the supplied capacity. The append frame includes the new
terminator and preserves every byte outside the written range.

The AArch64 two-window copy already took checked addresses and extents,
but its ordinary-Rust instruction wrapper broke the proof chain. Put the
same instructions in the typed leaf. V8 names their exact access and copy
semantics: the second window starts at the end minus its width, overlapping
windows copy the same source values, and no address outside the promised
range is touched. The independent source-pinned lift covers all widths. A
changed store address is refused by both the lift and the native frame check.
This closes the same leaf used by AArch64 `strcpy` and `stpcpy`; their public
contracts already give the exact stop and return address.

The x86-64 path uses the shared V6 source mask; AArch64 uses V7 and V8.
I14/I16, U3 and O2/O3/O6/O7 retain their original scopes. The caller rights
are conditional C premises, not synthesized from raw pointer values. The
proof map still counts the padding loop conservatively; no termination
promotion is claimed in this trial. The first Arm run proved the core but
Clippy refused identity casts because `c_char` is `u8` on that target. Use
the existing target-scoped lint allowance for these ABI casts. Compare all
importer objects with the step-126 base before accepting the change.
