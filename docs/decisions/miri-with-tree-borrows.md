# Interpret the shipped Rust with Miri

Verus's memory permissions do not check the executable Rust aliasing model.
Use the pinned upstream Miri (MIT or Apache-2.0) to check selected executions
with Tree Borrows, strict provenance and symbolic alignment enabled. Cargo
points at the shipped sources rather than a translated copy. One Linux runner
can interpret the two Linux targets without executing their machine code.

The first trial, Actions run 52848655682, installed the tool and built the
x86-64 sysroot in 15.4 seconds; building and starting the four seeds took
10.3 seconds. It stopped on the parser's first `free`: Miri's foreign shim
expects one argument, while the caller's MIR still carries an erased tracked
argument (U3). Keep the Verus contract and native declaration as they are, and
adapt only the interpreted allocator boundary to Miri's C shim. Do not turn
off ABI checking for the suite. The trial gave no memory-coverage result.

The benefits are access to live Rust pointers and to some concurrent
executions. The limits are the interpreter's experimental aliasing model,
selected inputs and schedules, and inability to test native assembly, page
over-reads or raw syscalls. Keep the native and Verus checks. Remove the
allocator adapter if a pinned Miri version can model that boundary directly.
