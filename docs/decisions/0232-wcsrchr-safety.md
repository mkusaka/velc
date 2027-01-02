# 0232: Verify the reverse wide-character search entry

**2027-01-02 · Adopted**

After the bounded length entry, `wcsrchr` is tied for the next eligible
one-name, two-target safety gain. The C entry takes the initialized
wide-word loan through the first NUL (I14 and U3) and passes that same
loan, pointer and key to the existing checked reverse search. It no
longer fabricates a view in ordinary Rust. There is no new assumption
or whole result or termination claim.

The proof control shifts the actual search pointer without shifting the
loan. The native wide matrix checks last matches, absent keys and the
terminating word in 1,500 guard-page cases. Compare the whole unchanged
product to step-127 base `1b20e048` on both CPUs and use the static and
owned PIE providers against pinned musl. Both CPUs passed these exact-base
comparisons, assembly, the changed-operand refusal and Verus/rustc parity
(53225221599). Plain Cargo, global negatives and contracts-only passed.
The map changes only the two safety rows. There is one read view, no
length parameter (and hence no zero-length null case), and no extra
caller condition on the key or on the view beyond the first NUL.
