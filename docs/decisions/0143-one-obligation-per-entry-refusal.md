# 0143: Bind an entry refusal to one comparison and one obligation

**2027-01-01 · Adopted**

`defined!` comparisons report at the invocation. An entry mutant now names
its symbol and expected obligation alike: `malloc` must fail a postcondition;
`free` and `__velc_open_plain` must fail a precondition. Give the allocator
comparisons separate lines. A grouped invocation, a neighboring invocation,
a different obligation or a failed assertion cannot satisfy the gate. The
fixture checks all of those against the rebuilt import path.

The contract check index accepts only top-level declarations. This avoids
claiming that a check in a target-gated parent module exists on both CPUs.
The fixture adds exactly such a parent; the checker now refuses it. It also
refuses the other macro delimiters, an attribute that it cannot read, a raw
identifier and code that is not ASCII. The index looks at the text and is not
a Rust parser: it finds a mistake before a run. What binds is the native
runner on each CPU, which compares the checks linked into the program with
the table.

Return the `logb` and `logbf` branch expressions directly. This fixes the
plain Cargo Clippy diagnostic without changing their contracts, operations or
branch order. The proof-map index describes indirect calls without assigning
a target to them; record 0137 points to the newer diagnostic-prefix rule.
