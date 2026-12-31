# 0114: Attribute calls from executable source

**2026-12-31 · Adopted**

This refines [0032](0032-keep-proof-map-conservative.md);
it does not add any function proof or change the criteria for a result verdict.

The name-based graph confused locals in erased `Tracked` arguments with real
functions, treated field reads as method calls, and matched a known buffer
receiver to methods on unrelated types. For example, `__fwritable`'s `flags`
argument reached the monetary formatter, and `__fbufsize`'s call of `capacity`
reached `File::capacity` as well as the actual `Buffer::capacity`.

Record parsed Verus proof ranges in the scanner. Exclude them from executable
call discovery without changing the source used for contract and trust review.
Resolve supported inherent calls from stated parameter, return and field types.
Keep the wide set if any matching call site is unresolved. Preserve macro
fallbacks, function-valued arguments, implicit operators and destructors, and
architecture-specific branches. An imported module's free function is not a
same-named associated function merely because both live in the same file.

The comparison of every edge before and after found two calls that the map did
not count. One at the end of a range, `..f(x)`, was read as a method. The scan
in `CStr::from_ptr` stands in core and is a loop: without it `getlogin_r`
would have reached `by form` although it runs `strlen`. Both count now, and
some entries that reach the scan lose `by form`.

This is not Rust type checking or MIR. Unparsed macro expansions, inferred
receivers, generic and dynamic dispatch, ambiguous names and unsupported cfg
expressions may still over-approximate the graph. Other loops inside core or
the compiler's copies, such as `copy_nonoverlapping` as a call of `memcpy`
and slice iterators, are still not counted under `by form`. These changes never
use the absence of a machine call to erase an inlined source callee. Every verdict
speaks of the source: a proven entry may still call `strlen` or `memset` where
the compiler put one in place of a verified loop, as in `getsubopt`. The machine
cross-check complements but does not replace source review.

`verification/proof_map.py --test` retains an executable call spelled like a
proof call, an inlined helper, a function pointer, a trait-object call, an
architecture-specific call, a method whose receiver has no stated type, and a
call at the end of a range, and a parameter rebound by a pattern in braces or
in a function inside. A resolver that drops any one of them is refused.
`WHOLE` and the trust pins are unchanged.
