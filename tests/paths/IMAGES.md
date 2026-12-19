# Scope of path and string-duplication proofs

For writable valid C paths, libgen distinguishes empty dot, all-slash root, basename within the input, dirname on a root component, and a retained parent. The actual nonempty workers refine the returned address and complete observed byte sequence. Basename preserves all bytes outside the trailing slash interval (all-slash retains byte 0). Dirname returns a read-only literal without a store, or changes exactly the byte after the retained parent to NUL. Raw C reads, the effect of a single raw store, literal storage, and caller lifetime are boundaries. No filesystem lookups occur.

For strdup/strndup the new allocation starts with no observed initialized bytes. On successful allocation the actual copying loop proves all n+1 slots initialized with exactly the input prefix and final NUL. No assumption of initial zero-fill; allocator and pointer lifetime remain external.

The fixture enumerates all paths of length 0 through 8 over slash, a regular character and a high-bit byte plus NULL input. It compares whole surrounding buffers and result aliases. Separate upstream parity, allocator failure and guard tests are retained. Three verifier-only mutants select the wrong trailing byte, wrong dirname literal or wrong duplication terminator.
