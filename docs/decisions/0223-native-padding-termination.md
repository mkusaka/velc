# 0223: Bound the native string padding loops

**2027-01-02 · Adopted**

On the step-127 base `92d7ab43`, both the published and live maps have
one termination reason among rows with proved safety and result:
`pad_at`, blocking 14 rows (6 Arm, 8 x86-64).

Keep the existing V4 instructions and operands. Verus proves that the
exclusive end of the actual padding window fits without wrap. The
source-pinned instruction lift checks that every returning back edge
strictly reduces a nonnegative measure. The x86-64 REP and AArch64 byte
paths reduce the count by one. AArch64 vector stores advance by 16 toward
`start + count - 16`, followed by a fixed final store; the guarded
advance stays within the window. The proof assumes the existing V4
ordinary-memory instruction model, not that any arbitrary inline asm
ends. The lift rejects a zero decrement or a missing pointer advance;
independent stalled-step queries admit counterexamples for those cases.
Changing the scalar decrement in the source also makes the proof map
withdraw the bounded-loop credit. The mixed evidence is not a Verus
proof of the assembly.

## C call scope

* `strcpy` and `stpcpy` need a terminated readable source and only the
  written prefix of the destination. `strcat` writes its old terminator
  and the appended suffix. A nonempty overlap with its existing prefix
  would share that terminator with the copied source. Disjoint regions
  in one allocation do not require different allocation provenance.
* `strncpy` and `stpncpy` allow an unterminated source of exactly `n`
  readable bytes or a shorter terminated prefix, and write `n` bytes.
  At `n = 0` empty extents suffice, even at null addresses; the leaf is
  called only when the unwritten tail is nonempty. A maximal real object
  uses the same measure. A maximal numerical bound buys no addresses
  beyond those C actually lends.
* The `strxfrm` entries, which are outside the 14 ranked rows, borrow
  the destination only when the key fits. No write or destination loan
  is required with `n = 0` or on insufficient capacity. Their modeled
  locale and result scope are unchanged.
* Keep `strlcat` partly: for example, the bounded no-write call
  `strlcat(buf, buf, 2)` with `buf` initially `"abcd"` has shared reads
  but no appending. Its exclusive full-capacity destination loan cannot
  represent that case. Keep `strncat` and `strlcpy` partly as well: the
  contracts have not established the read-only alias cases (respectively
  a destination prefix outside the copied interval, and an untouched
  destination tail when no source characters are copied). Do not use
  `restrict` to infer disjointness of read-only accesses. See the overlap
  and return-value wording in POSIX.1-2024 `strncat` and `strlcat`.

Eight of the ranked rows can lose the partial termination verdict. Eight
additional rows outside that ranking gain the bounded-loop evidence:
Arm `strncpy` and `stpncpy`, and both targets for `strxfrm`, `strxfrm_l`
and `__strxfrm_l`. Four strerror rows retain other blockers. Safety,
result and premise columns are unchanged. Exact-base native qualification
53227243695 matched every product path on Arm and in all four x86-64
profiles. Both targets passed assembly, the scoped proof wrong version,
Verus/rustc parity, and the static and owned PIE padding fixtures (33,800
frames per provider). Source gates, plain Cargo and global negatives
passed.
