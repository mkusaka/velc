# Machine-code checks

CI runs `check.sh` on the output of its existing builds: the split archives
and native interpreter DSOs on both targets, plus the hosted x86-64 DSO for
the emitted memory functions checked below. The script also runs the controls. It does not produce an object.
For a work run without the full release verification, request
`bash tools/lab/run.sh x86_64 asm` or `bash tools/lab/run.sh aarch64 asm`.
The work task builds its own library; x86-64 work builds are rustc-only.

The shared ELF reader requires ET_DYN and executable file-backed mapping for
linked code, and ET_REL inside an archive. Its relocation table is closed.
Widths come from the [AMD64 psABI relocation table](https://gitlab.com/x86-psABIs/x86-64-ABI/-/blob/e1ce098331da5dbd66e1ffc74162380bcc213236/x86-64-ABI/object-files.tex)
(32-bit fields and 64-bit ELF words) and [AAELF64](https://github.com/ARM-software/abi-aa/blob/2025Q1/aaelf64/aaelf64.rst#relocations)
(one instruction word or the specified data size, including eight bytes for
`GOTREL64`). For GNU ld, `elf_x86_64_convert_load_reloc` in
[binutils 2.44](https://gnu.googlesource.com/binutils-gdb/+/refs/tags/binutils-2_44/bfd/elf64-x86-64.c)
can change the opcode of a plain GOTPCREL MOV to LEA at `r_offset-2`.
GOTPCREL and GOTPCRELX have a write envelope of `[-2,4)`; the
REX_GOTPCRELX form includes its prefix at `[-3,4)`. Arm's admitted instruction
relocations do not span multiple words in
[binutils 2.42](https://gnu.googlesource.com/binutils-gdb/+/refs/tags/binutils-2_42/bfd/elfnn-aarch64.c).
Unlisted types, reserved numbers and symbol-sized writes are refused. This
includes unneeded x86-64 TLS relaxations such as TLSGD, TLSLD, GOTTPOFF and
GOTPC32_TLSDESC; linkers can rewrite beyond their nominal displacement
(e.g. the TLS relaxation routines in [LLD 18.1.8](https://github.com/llvm/llvm-project/blob/llvmorg-18.1.8/lld/ELF/Arch/X86_64.cpp)).
For a DSO the build must supply relocation sections that correspond to the
loader's relocation tables; the reader does not establish that correspondence.

A dynamic-symbol absence check requires the `PT_DYNAMIC` symbol and
string tables to match their file-backed sections. It also requires the
scanned symbol count to equal `DT_HASH.nchain`, bounds all SysV indices,
and requires every nonempty GNU hash bucket to start and terminate in that
same range. A row cannot be hidden by shortening only `sh_size`. The
reader assumes ordinary non-overlapping linker mappings without loader
rewrites to this metadata. It does not check the hash values, bloom hits,
or that a particular positive export is reachable by name through a hash
lookup.

## Source inventory

```sh
python3 verification/asm/inventory.py x86_64 --wrong
python3 verification/asm/inventory.py aarch64 --wrong
```

The TSV lists the inline, naked and global assembly macros for the requested
CPU and their `.S` inputs, plus the independently assembled start objects and
hosted `fnmatch` trampoline. It reads the checked-in trust ledger for target,
context and unit membership, without writing or refreshing it. The independent
source scan checks macro locations and literal assembly includes; an unlisted
`.S` file under `crates/` or `tools/` is an error. Dropping a macro row, dropping
the include set, or adding an unlisted file must fail. This scan counts source
sites, not macro expansions, instructions, functions, or proofs. Later stages
need the built objects to resolve macro variants, link reachability and aliases
that emit no instructions.

The command prints one row for each inline, naked or global site and for each
standalone file of the CPU; the second column is the kind.

## Page geometry for 16-byte reads

```sh
python3 verification/asm/pages.py --z3 "$VERUS_DIR/z3"
```

The check separates the arithmetic in `in_page` / `block_in_page` of
`crates/velc-string/src/length.rs` from the machine-code obligation. For all
64-bit addresses and every lane 0–15, and each representable power-of-two kernel
page size at least 4096, a 16-byte-aligned load does not wrap and stays in one
page. A load rounded down to 16 bytes stays in the page of the promised byte.
For AArch64's unaligned alternative, a 4096-byte offset at most 4080 suffices
for the same result. This uses that hardware pages are aligned to their size;
it does not change or establish the readable-page premise I16. It does not yet
establish which addresses/widths the compiler uses, that a same-page extra lane
may legally be loaded, or that a function ignores lanes outside the C object.

Z3 must find a crossing with 4096-byte pages when alignment is missing (start
4081), when the round-down is to eight rather than 16 (start 4088), and when
the guard allows 4081. Table and SMT outputs are not a search over sample
addresses; the three positive queries ask for counterexamples over the entire
bit-vector domain and must be UNSAT.

## Emitted x86-64 `strlen`

```sh
python3 verification/asm/pages.py --z3 "$VERUS_DIR/z3"
python3 verification/asm/strlen_x86.py target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
```

This checks the emitted entry against the first-NUL result of
`crates/velc-string/src/lib.rs:strlen` using a separate byte-at-a-time model.
The premise is a stable C string readable through the first NUL with a
representable extent, ordinary memory and I16. It does not establish I16.

The decoder checks all 99 bytes (29 instructions), including the forward
branch to the one return and the one loop back edge. The proof queries cover:

- **Prefix:** every input pointer and every 16-byte memory image, including
  arbitrary bytes before the pointer. The MOVDQA address is the address
  rounded down to 16. The shifted comparison mask selects the first zero in
  the suffix, or the loop starts just after this block.
- **Loop address:** arbitrary incoming index at the loop cutpoint, with its
  abstract previous block aligned and a representable next address. The
  initial index points to the first block, the load address is the next
  aligned block, and updating the index gives that same next block as the
  previous one for the next iteration. The page-geometry check then applies
  to both MOVDQA sites.
- **Loop result:** every 16-byte memory image. If all bytes are nonzero the
  loop continues; otherwise it adds the first zero's lane to the block index.
  It executes TZCNT only on nonzero input; the BSF decoding on CPUs without
  BMI1 agrees for that input. No following instruction uses those flags.

These are universal prefix and loop-step queries, not a finite unrolling of
arbitrary-length strings. The composition argument is by successive blocks:
under the C-string premise a next block is reached only if all its preceding
bytes in the string are nonzero, so its first byte is readable and its
address is representable. The block containing the first zero returns its
index, independently of any later lane. I16 justifies extra same-page reads.
There are no user-data stores or stack writes; RET reads the caller's return
slot and advances RSP by eight, no other instruction changes RSP. All
callee-saved registers and DF remain unchanged; arithmetic condition flags
are caller-clobbered. The check assumes the declared x86-64 ABI and SSE2.

Negative controls change the prefix mask to seven, the pointer stride to
eight, and the loop mask to exclude lane 15. Each must produce SAT in the
named query; the prefix-mask mutant also invalidates loop initialization.
A same-size artifact mutation must independently fail SHA-256. This is not
an independent check of the decoder/ISA model or of the compiler in general.

## Emitted AArch64 `strlen`

```sh
python3 verification/asm/pages.py --z3 "$VERUS/z3"
python3 verification/asm/strlen_arm.py "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

The check compares the normal path with the same first-NUL contract as the
x86-64 entry. I14 bounds the string by `isize::MAX` bytes. The model quantifies
over all starting 64-bit addresses, stable strings with first-NUL index below
2^63 and a representable address for that index, and arbitrary 128-bit load
images consistent with such a string. I16 is still needed to actually read
extra lanes. SHA-256 covers the whole 396-byte symbol (99 instructions),
including fallback bytes not used under this premise.

- The prefix aligns down the first address. `CMEQ`, `SHRN` and `FMOV` produce
  one four-bit mark per byte. `LSRV` drops all marks before the input pointer;
  `RBIT`/`CLZ` and the subsequent shift produce the position relative to that
  pointer. The SAT query checks against an independent byte-at-a-time search
  through the suffix, and checks that a miss establishes the loop's first
  aligned index, not past the first NUL.
- At the vector loop cutpoint the index is at most the first-NUL index, and
  its address is aligned. Every possible block is compared with a bytewise
  search. A hit reaches the scalar check with the exact index. A miss advances
  by 16, still aligned and not past the first NUL. `CMN` and `B.LO` necessarily
  take the back edge on a miss under I14; their exceptional fallthrough need
  not be executed by this model. Both vector load sites use the page lemma.
- The scalar join with the exact index cannot take its exceptional `B.HI`.
  The first scalar load reads the same zero from the stable string, and `CBZ`
  reaches the one modeled return. Offsets and targets of all branches in
  these fragments are checked against the actual encodings.

Composition uses the increasing index invariant, not a finite loop unroll.
Neither other fallback paths nor strings outside the stated premises are
proved. The modeled paths make no data stores, do not change SP or x30, and
write only caller-clobbered registers (including V0) and NZCV. The controls
change the alignment mask, loop step, and the final load displacement; each
must give SAT for its respective query and its changed artifact must fail the
byte pin.

## Emitted x86-64 `memcmp`

```sh
python3 verification/asm/memcmp_x86.py target --z3 "$VERUS_DIR/z3"
```

Checks public `memcmp` in `libvelc.a`, `libc.so`, and `libvelc.so` for default,
SSE2, AVX2, and direct profiles. It decodes the 1357-byte dispatched body
and the 868-byte SSE2 body. The full span is hashed after binding the two
relocation fields to the indexed archive definitions or linked cache and
helper addresses. Public binding checks the archive index or the export row
mapped via `PT_DYNAMIC`, not the dynamic loader's hash lookup.

The reference is the portable comparison in `velc-mem`: return zero if all
bytes match, otherwise subtract the right unsigned byte from the left at the
first mismatch. The inputs are stable, readable, possibly overlapping ranges
in ordinary memory, with non-wrapping ends. `n` and the first mismatch
(or `n` if equal) span the 64-bit domain under these premises. There are no
reads beyond either `n`-byte range, including vector loads, and no writes to
the inputs. Ten straight-line SIMD queries check every lane of the masks and
the 128-byte all-equal tests. The routing queries check the entry and each
loop step with modulo-2^64 register semantics, an equal prefix and a strictly
advancing cursor on each back edge. A transition to another cutpoint goes to
a smaller block. This is induction, not a bound on the number of iterations.

RIP-relative cache access and the cold call are bound to their actual targets.
The check assumes the cache and detector satisfy `supported`/`remembered`
(I17): each selected level permits its SIMD instructions, the warm value is
0–2 or 255, and the cold detector returns 0–2. The frame checker decodes
both emitted detector shapes, takes both sides of each forward branch,
and checks that CPUID's RBX write is undone and the private stack word is
released on every return. It binds the only call and cache store in each
archive and DSO, and checks the called XGETBV leaf's register-only frame.
It checks neither the feature calculation nor cache concurrency.
The entry spills RBX/R14/R15 to three stack slots, calls with 16-byte alignment
when cold, and restores its stack and callee-saved registers before RET.
Only the three slots and the call's return slot are written by the checked
body; the detector can write its own frame and cache. DF is unchanged under
the SysV premise; arithmetic flags are caller-clobbered. The flags that steer
a branch or `SETE` are modeled; no route consumes BSF/TZCNT flags.

Both BMI1 TZCNT and its legacy BSF decoding are checked. On zero the latter
preserves the destination, allowing the Intel SDM's upper-half clearing case
on 32-bit operands. The emitted equal four-byte head preloads 32 in the low
half and then uses a 32-bit shift, so either legacy behavior advances four
bytes. For length five and an unequal fifth byte, the arbitrary-zero-result
mutant permits a zero scan index and an incorrect equality result. A changed
preload and a changed SIMD address also give SAT; the preload mutation fails
the byte pin. Metadata-only controls move the public export, add an index
row, and redirect each linked dispatch displacement independently.

A diagnostic disassembly of the default x86-64 archive found 40 BSF, 48 BSR,
and 50 TZCNT sites (TZCNT includes the legacy BSF encodings). A nearby-preload
scan flagged only `memcmp` as a zero-source candidate. The `strlen` model
above independently excludes zero at its scan. The diagnostic did not
establish zero-source reachability or exclusion for the other functions.

## Emitted AArch64 `memcmp`

```sh
python3 verification/asm/memcmp_arm.py "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

Checks all 1116 emitted bytes from the archive and interpreter against the
portable unsigned first-byte difference used by `comparing` in
`crates/velc-mem/src/lib.rs`. For any two stable, readable, non-wrapping
ranges (possibly overlapping), return zero when equal or subtract the
first different pair as unsigned bytes. Checks the public index/export
and full byte pin. There is no stack frame, call, store, callee-saved
register change or cancellation window; comparison flags are scratch.

The bit-vector lift proves that the loaded 16/64-byte masks mark exactly
matching bytes, and that the 128-byte XOR/OR/UMAXP test is zero exactly
when the entire block matches. Separate index lemmas connect RBIT/CLZ
and its scalar sentinel to the first set byte, nibble or bit. The routing
model uses an arbitrary first mismatch offset, or length for equality.
It checks the bounds and corresponding offsets of each load, preserves
that offset through head/tail and loop paths, and verifies each terminal
zero or unsigned subtraction. Its four loop cutpoints advance strictly
or go to a narrower scan; it does not unroll lengths to a finite bound.
Ordinary little-endian AArch64 memory and stable observed bytes are
premises; the mask proofs start from arbitrary successfully loaded values.

Wrong SHRN/AND/OR and wrong branch, load address and cursor stride give
SAT and fail the artifact hash. A wrong scalar sentinel gives SAT in its
lemma. Separate metadata-only controls fail the public entry checks.

## Emitted `bcmp`

```sh
python3 verification/asm/bcmp_forward.py x86_64 target/velc/{libvelc.a,libc.so,libvelc.so}
python3 verification/asm/bcmp_forward.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so"
```

The one tail instruction preserves the original comparison arguments and
return state. The split archive must relocate to the indexed `memcmp`;
each DSO must actually branch to that owned export, through the checked
relative GOT relocation on x86-64. The pinned musl `bcmp` likewise returns
`memcmp`'s exact result. The byte comparison and its termination are
those of the independently checked V3 callee. V16 adds only wrapper and
binding assumptions, not a Rust pointer-safety or replacement-body proof.
A linked call in place of the tail transfer, a prepended callee-saved register
clobber, wrong relocation symbol, wrong destination, extra archive index,
and moved export all fail the check.

## Emitted x86-64 `memcpy`

```sh
python3 verification/asm/memcpy_x86.py target --z3 "$VERUS_DIR/z3"
```

Checks disjoint copy in `libvelc.a`, `libc.so`, and `libvelc.so` across
all four profiles, against the `velc-mem` contract. The destination is
exclusively writable, the source stable, both ranges non-wrapping in
ordinary memory, and DF is clear on entry (SysV). For any length and bit
patterns under those premises, the destination gets every byte at the
same offset, the return is the original destination, and no copy-path
access exceeds either range. `REP MOVSB` is modeled as the forward copy
of exactly the decoded RCX count, including its pointer and count updates.

The decoder covers the disjoint paths of the 2041/2057/1320-byte bodies
(252/253/215 visited instructions). The entry proof excludes the backward
branch for disjoint ranges. Entry and universal 128-byte loop-step queries
establish an already copied prefix, advances and bounds; they are not a
finite-length unroll. The archive index and dynamic export must select the
pinned bodies. For dispatched variants the two cache references and two
cold calls must resolve to the same checked dispatch targets as `memcmp`
before hashing. The hash covers the full body; overlap is outside these
disjoint queries and checked separately below. Dynamic hash lookup is not
modeled.

The dispatched body saves RBX/R14/R15 in three slots, maintains 16-byte
call alignment and restores the saved registers before RET; the SSE2 body
needs no frame. Only the destination, spill slots and cold call return slot
are written by the checked body. The detector can write its cache and own
frame. Its feature result is assumed as for `memcmp`; its ABI frame is checked.
Arithmetic flags and SIMD temporaries are caller-clobbered. There is no
cancellation point. A wrong store displacement, REP count, and loop stride
each give SAT and fail the pin. Metadata-only controls alter the public
index or export; another control independently redirects each linked
displacement.

## Emitted x86-64 `memmove`

The same `memcpy_x86.py` command checks the independently indexed and
exported `memmove` in all four profiles, in the split archive, interpreter
and hosted DSO. It binds the same dispatch calls and cache references and
requires identical canonical bytes to `memcpy` in each profile. Therefore
the disjoint cases use the existing `memcpy` proof and its controls. The
additional queries cover exact pointer equality and genuine overlap in
both directions. No canonical byte or provider check is skipped for the
direct profile; the solver result is reused only on identical bytes.

The reference is `transfer::moved`: copy each byte from the single initial
image, write nothing outside the destination, and return its original
address. Both ranges are non-wrapping and valid; no other thread changes
the source or uses the destination. Neither range overlaps the ABI frame
(including the detector's frame) or its cache. DF is clear on entry, and
the native ISA/cache and detector premises are as in the `memcpy` check.

Musl 1.2.6 `src/string/x86_64/memmove.s` uses `MOV`/`SUB`/`CMP`/`JAE`
to jump to `__memcpy_fwd` unless the destination starts inside the source.
Velc implements that same directional decision with `SUB` and comparisons,
with an early equality return for large copies. Musl's backward path
moves the length to RCX, uses two LEAs to address the last bytes, then
executes `STD; REP MOVSB; CLD`, computes the original destination with LEA,
and returns. Velc instead subtracts 128 per backward step: for each group,
load all the SSE2, YMM, or ZMM source lanes, then store them. Near the end
it copies the remaining prefix using two bounded windows. Leftward overlap
uses the forward vector route. The emitted `REP MOVSB` is disjoint-only,
not a backward `STD` sequence. Its attempted entry on an overlapping path
is an explicit check failure.

There are three overlap queries for SSE2 and seven for each dispatched
shape. The entry and loop cutpoints range over all permitted addresses,
lengths and cursor values. A load must remain in the still-unprocessed
source band and must not read bytes from a preceding write in its fragment.
At each back edge the writes extend the copied prefix or suffix and do not
clobber the unprocessed destination band. The remaining byte count is
`cur` backward or `n - cur` forward; it decreases by 128 without wrap on
each back edge. Exact bounds and coverage of an arbitrary byte offset
establish the final image, without a finite loop or length bound. Saved registers and the
stack frame, alignment at the detector call, DF, and other condition flags
have the same argument as for `memcpy`. Neither direction is a cancellation
point. All four native memory callee checks reject a planted write to a
callee-saved register. The x86 cold detector additionally rejects losing
the incoming RBX value across CPUID.

The reversed branch must give SAT. A two-byte short rewind and early
stores in either direction must give SAT for a physical read after write.
At length 129, the rewind with destination one byte above source can copy
old source byte 1 to destination offset 2. An early backward store with destination 16
bytes higher corrupts byte 17; the early forward store with source 112
bytes higher corrupts byte 0. These witnesses do not bound the positive
queries. Changed instruction bytes, public binding and each redirected
linked dispatch displacement are refused.

## Emitted AArch64 `memcpy`

```sh
python3 verification/asm/memcpy_arm.py "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

Uses the emitted 1212-byte body from both SDK artifacts. The public index
and export, byte hash and instruction decode must agree. The comparison is
with `memcpy` in `crates/velc-mem/src/lib.rs`: two disjoint, non-wrapping
byte ranges in ordinary accessible memory (I15); the source is stable and
the caller supplies exclusive writable destination access for the duration. The expected return is the original destination.
Stack, LR and callee-saved registers are untouched; comparisons may change
NZCV. There is no cancellation window.

Two queries cover arbitrary 64-bit addresses and lengths under these
premises. The entry query checks small head/tail copies and entry to the
aligned loop, and excludes the two overlap-only loops. The aligned loop
query assumes an already-copied prefix and checks the 64-byte step, valid
successor state or final completion. For each load and store it proves the
whole access is in its designated range. The decoder tracks a store's
loaded value with its input offset and width and proves it copies the exact
source bytes for that destination offset. Together with coverage at an
arbitrary byte offset this gives the final image; no finite length sweep is
used. Source/destination disjointness ensures prior stores cannot alter a
later load. The overlapping `memmove` paths are decoded and pinned, but not
proved here. Integer residues implement the exact 64-bit arithmetic;
unsigned comparisons and offsets are reduced modulo 2^64.

Wrong small-tail address, overlap branch, paired store source and aligned
loop stride each give SAT and fail the artifact pin. The branch control
specifically rejects reaching a loop outside this disjoint proof; it does
not claim the changed branch corrupts disjoint copies. Separately, changing
only the archive index or the DSO export location is refused.

## Emitted AArch64 `memmove`

```sh
python3 verification/asm/memmove_arm.py "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

The public `memmove` is a separate symbol with the same 1212 bytes as
`memcpy`; both the archive index and the linked export are checked for
`memmove` itself. This check additionally permits overlap. The reference is
`transfer::moved`: each destination byte takes its corresponding value
from the single pre-call memory image, all other bytes are unchanged,
and the return is the original destination. The caller supplies valid,
non-wrapping regions of flat ordinary memory, a source that nobody changes and
a destination that nobody else accesses during the call, as in I15 of
[the assumptions](../../docs/assumptions.md). Source and destination may coincide.

Musl 1.2.6's Arm path is `src/string/memmove.c`, not a handwritten entry.
It returns for equal addresses, calls `memcpy` when its disjoint test holds,
and otherwise copies using alignment-dependent word loops and byte tails.
Velc's emitted route uses `CMP`/`SUBS`/`CCMP` to select equality, direction
and disjoint paths. Short copies load both head and tail before storing;
the directional loops stage all eight Q-register loads before paired
stores and move the cursor by 128 toward the remaining data in each round;
the backward loop does so before its loads. The
separate aligned loop for disjoint ranges advances by 64 and finishes with
an end-anchored block; the scalar and paired vector tails use exact widths.

Four counterexample queries check the entry fragments, aligned loop, and
each overlap direction. Every issued load and store stays inside its own
region. An access takes its bytes from the original source snapshot: for
an overlap loop, a load must lie in the unprocessed band, beyond any
prior copied bytes in that direction and clear of any earlier store in the
fragment. At a directional back edge the stores extend the processed prefix
or suffix, leaving the next unprocessed band intact. At every return the union covers
any chosen destination offset; on the equality path the original image
already has the desired values. The invariant advances at each back edge,
not an unroll over selected lengths or overlap distances. SP, LR and
callee-saved registers stay unchanged; condition instructions may change
NZCV. The entry writes no stack and adds no deferred cancellation point.

The wrong direction test and the aligned stride must give SAT. The wrong
direction can corrupt destination byte 16 at length 129 with destination
16 bytes above a 16-byte-aligned source. The wrong stride leaves byte 80
unwritten for disjoint, 16-byte-aligned buffers of length 256. Wrong store
order must also give SAT for physical overlap with a later load at length
129: destination one byte higher on the backward path (wrong byte 33), or
source 96 bytes higher on the forward path (wrong byte 0). These concrete
witnesses are not bounds on the positive queries. A change of the bytes of the function
fails the hash, and the moved export and extra index are refused.

## Emitted `bcopy` and `mempcpy` forwarding

```sh
python3 verification/asm/copy_forward.py x86_64 target/velc/{libvelc.a,libc.so,libvelc.so}
python3 verification/asm/copy_forward.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so"
```

The checker decodes the actual wrappers. `bcopy` permutes the three incoming
arguments, preserves the return state and tail-branches to `memmove`.
`mempcpy` passes the arguments unchanged to `memcpy` and adds the original
count to the saved destination, not to an arbitrary caller-saved register.
The fixed stack sequences reserve an aligned call frame and restore the
saved registers and return state; only that private frame is touched by the
wrapper. The copy effects and loop bounds come from the separate V3 callee
checks, including overlapping `bcopy` ranges. V14 names the wrapper ABI and
binding assumptions. This is not a Rust provenance claim or a theorem about
replacement bodies.

The split archives must name the exact relocation targets and their indexed
members. In each DSO the Arm branch reaches the owned definition, and the
x86-64 RIP-relative indirection selects the loader's relative relocation to
the owned definition. The assembly job checks every x86-64 profile. Altered
arguments, a wrong address sum, a clobbered ABI register, a wrong relocation
symbol, a redirected slot or branch, and wrong archive and dynamic owners
must fail their respective checks.

## Emitted `wmemcpy` and `wmemmove`

`wide_transfer.py` checks the two public wide transfers in each split
archive and owned interpreter. It verifies the unsigned guard, exact
four-byte scaling, unchanged pointers and return state, and the distinct
`memcpy` and `memmove` bindings. Z3 checks the guard over all 64-bit counts
and the scaling over all admitted positive counts; wrong immediates give
SAT. At zero there is no data access. The byte-transfer and termination
proofs then give the original destination and a word-for-word copy of the
original representation, with overlap admitted only for `wmemmove`.
There is no Rust safety claim or musl comparison for impossible positive
extents. x86-64's hosted DSO is checked separately for omission.

## Emitted x86-64 `memset`

```sh
python3 verification/asm/memset_x86.py target/velc/{libvelc.a,libc.so,libvelc.so} --z3 "$VERUS_DIR/z3"
```

The decoder checks the whole 431-byte body in the standalone archive,
interpreter and hosted DSO. All four x86-64 build profiles must contain the
same bytes; the solver runs once and each artifact gets a hash control.
On both CPUs the archive's sole index entry must name the member defining
the checked `memset`. Each DSO's public function in the dynamic symbol and
string tables named by `PT_DYNAMIC` must have the same address and size as
the checked executable span. A planted extra archive index row and a changed
DSO export address are rejected with the instruction bytes unchanged. This
is an export-location check, not a proof of dynamic symbol hash lookup.
The contract is `setting` in `crates/velc-mem/src/lib.rs`: return the original
destination, write `value & 255` to every byte of the range and touch no
other data bytes. The query ranges over all 64-bit destinations and lengths
with a non-wrapping end, arbitrary low 32 input bits and any byte offset.
Ordinary writable memory and the SysV x86-64 ABI (including DF clear) are
required. There are no data loads, calls, or stack writes; callee-saved
registers and DF remain unchanged. Arithmetic flags can change.

The entry query covers the `REP STOSB` branch using its exact forward write
interval, the overlapping head/tail stores, and initialization of the
128-byte SIMD loop. The loop query assumes the already-painted prefix, its
cursor and register invariant, then checks all emitted stores (including
byte values), the successor cursor and coverage through return. The cursor
advances by 128 and the remaining length strictly decreases on the back
edge. This is a loop-step check, not an unroll over selected lengths. The
REP destination register, a SIMD store displacement, and the cursor stride
are changed independently and must give SAT and fail the artifact hash.

## Emitted AArch64 `memset`

```sh
python3 verification/asm/memset_arm.py "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

The decoder checks all 420 bytes (105 instructions, including all fallbacks),
compared with the byte-fill contract of `crates/velc-mem/src/lib.rs:memset`.
For all 64-bit destinations and lengths with a representable one-past address,
all `int` values, all DCZID values and any byte offset being observed, the
entry returns its input destination and writes exactly the requested buffer
with the low eight bits of the input value. At size zero there is no store.
The memory premise is ordinary writable memory and no concurrent access.

The decoder symbolically follows both sides of each branch inside three
acyclic fragments: entry, one ordinary vector-loop step, and one DC ZVA-loop
step. Its two loop cutpoints carry the established filled prefix, remaining
count, cursor alignment, tail address, and fill byte. Each store is checked
for its value and both extent bounds; exact coverage is checked with an
arbitrary byte offset. All ordinary vector writes are decoded as one or two
adjacent stores of a repeated byte. The ZVA event is allowed only with an
aligned address and `DCZID_EL0 & 31 == 4`: the hardware then zeros exactly
64 bytes. That hardware behavior is a premise. Each return has covered the
entire range; each back edge keeps the invariant and advances by 64 bytes.
These are proof queries over full bit-vector inputs and one loop step, not
an unroll bound on eligible lengths. Buffer-relative address expressions
carry the common destination base separately by modular arithmetic; the
nonwrapping buffer premise makes their checked offsets physical addresses.

The assembly does not read the destination, write SP or x30, or write any
callee-saved register. It clobbers NZCV; there is no cancellation window.
The byte pin is checked independently for the split archive and DSO; the SMT
result is reused only for identical bytes. Wrong first-store offset, vector
loop stride, and ZVA address each produce SAT in their respective fragment;
a changed artifact must also fail SHA-256. No claims are made about device
memory, asynchronous observation of the buffer, or instruction execution
when ZVA is architecturally unavailable.

## Emitted `bzero` and `explicit_bzero`

```sh
python3 verification/asm/zero_forward.py x86_64 target/velc/{libvelc.a,libc.so,libvelc.so}
python3 verification/asm/zero_forward.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so"
```

The checker binds the actual tail branch from `bzero` and retained call from
`explicit_bzero` to the owned `memset`. It follows the original address and
count and the decoded zero fill argument; the explicit call restores the
incoming return state and saved registers. The V3 fill and termination
proofs apply at that binding. V15 names the decoder, static linker, loader
and private frame assumptions. This is a property of the shipped wrappers, not of
caller LTO, other copies of the data, or different compiler output.

The assembly job checks all x86-64 profiles. Wrong fill, count, frame,
relocation symbol or addend, linked target, ABI register clobber and archive
or dynamic owner are refused.

## `vfork` on x86-64 and AArch64

```sh
python3 verification/asm/vfork.py x86_64 target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/vfork.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

Reference: musl 1.2.6 `src/process/{x86_64,aarch64}/vfork.s` and
`src/internal/syscall_ret.c`. The velc entries are in
`crates/velc-procfd/src/standalone.rs`.

| x86-64 musl | x86-64 velc | Effect |
|---|---|---|
| `pop %rdx` | same | save return PC in a syscall-preserved register and release its stack slot |
| `mov $58,%eax` | same | choose `SYS_vfork` |
| `syscall` | same | Linux may return to parent and child, independently |
| `push %rdx` | same | restore the one return slot on either path |
| none | `cmp $-4095,%rax` | compare raw result as unsigned |
| none | `jae` error path | skip the helper for non-errors |
| none | `ret` | direct return for child 0 or successful parent |
| `mov %rax,%rdi` | same, on errors only | forward raw result to the Rust helper |
| `jmp __syscall_ret` | `jmp __velc_vfork_error` | tail-call result translation |

| AArch64 musl | AArch64 velc | Effect |
|---|---|---|
| `mov x8,#220` | same, moved after the two argument moves | choose `SYS_clone` |
| `mov x0,#0x4111` | same | `CLONE_VM` &#124; `CLONE_VFORK` &#124; `SIGCHLD` |
| `mov x1,#0` | same | use the caller stack, not a new child stack |
| `svc #0` | same | Linux may return to parent and child, independently |
| none | `cmn x0,#4095` | carry iff raw result is in the errno interval |
| `b __syscall_ret` | `b.hs __velc_vfork_error` | tail-call result translation only on errors |
| none | `ret` | direct return for child 0 or successful parent |

The checks decode exactly 26 or 28 bytes. For all raw 64-bit results the
branch enters the helper iff the unsigned result exceeds `-4096UL`, as in
musl. On that edge the raw word is passed unchanged; the helper's Rust errno
store and Linux's result semantics are not part of this harness. The direct
edge leaves the raw result in the return register (C observes its `pid_t`
part). The x86-64 model checks all incoming return addresses and an arbitrary
prior byte in the shared return slot, as well as arbitrary addresses of bytes
outside it. Under the ABI's aligned, readable/writable nonwrapping return
slot, POP and PUSH take RSP from entry RSP to entry RSP+8 and back. The one
store replaces exactly the incoming eight-byte slot with the saved PC. RET
uses that slot and advances RSP by eight; the error tail passes the intact
slot at its original alignment. AArch64 does not change SP or x30 and the
wrapper makes no user-memory access. No callee-saved register is changed
on either architecture. CMP and CMN change arithmetic condition flags;
this is not a flags-preserving ABI. There is no cancellation window here.
Linux's preservation of RDX (x86-64) or SP and x30 (AArch64), its suspension
of the parent, and lawful use of the shared stack by the child are premises.
This is not a proof of the kernel, the helper, or the shared-stack lifetime.

Only the tail displacement is canonicalized for SHA-256. For an archive it
must be the one expected relocation to the named helper, with the expected
kind, addend and zero encoded displacement. In the DSO the actual branch
must land at the executable helper's symbol address. Thus a layout change
can alter the encoded displacement without changing the pin, but the actual
branch must still resolve to that named helper. The controls
change the syscall number or clone flags, the errno test, and the return PC
source; the respective model query must say SAT. The byte pin, changed archive
relocation target and changed linked displacement are checked separately.

## Plain jump-buffer capture and resume

```sh
python3 verification/asm/jump_frame.py x86_64 target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/jump_frame.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

Compared with musl 1.2.6 `src/setjmp/{x86_64,aarch64}/{setjmp,longjmp}.s`.
The velc entries are in `crates/velc-c/src/jump.S` and `jump_aarch64.S`.
Matching loads/stores are paired by their context field below, even when
velc traverses the fields in a different order.

| x86-64 `setjmp`: musl | velc |
|---|---|
| `mov %rbx,(%rdi)` | same at slot 0, sixth store |
| `mov %rbp,8(%rdi)` | same at slot 8, fifth store |
| `mov %r12,16(%rdi)` | same at slot 16, fourth store |
| `mov %r13,24(%rdi)` | same at slot 24, third store |
| `mov %r14,32(%rdi)` | same at slot 32, second store |
| `mov %r15,40(%rdi)` | same at slot 40, first store |
| `lea 8(%rsp),%rdx` | `lea 8(%rsp),%rcx` |
| `mov %rdx,48(%rdi)` | `mov %rcx,48(%rdi)` |
| `mov (%rsp),%rdx` | `mov (%rsp),%rax` |
| `mov %rdx,56(%rdi)` | `mov %rax,56(%rdi)` |
| `xor %eax,%eax` | `sub %eax,%eax`; same zero result |
| `ret` | same |

| x86-64 `longjmp`: musl | velc `__velc_jump_resume` |
|---|---|
| `xor %eax,%eax`; `cmp $1,%esi`; `adc %esi,%eax` | `mov %esi,%eax`; velc normalizes zero before reaching the raw shim |
| `mov (%rdi),%rbx` | same, last non-stack GPR restore |
| `mov 8(%rdi),%rbp` | same, fifth non-stack GPR restore |
| `mov 16(%rdi),%r12` | same, fourth non-stack GPR restore |
| `mov 24(%rdi),%r13` | same, third non-stack GPR restore |
| `mov 32(%rdi),%r14` | same, second non-stack GPR restore |
| `mov 40(%rdi),%r15` | same, first non-stack GPR restore |
| `mov 48(%rdi),%rsp` | same |
| `jmp *56(%rdi)` | first `mov 56(%rdi),%r10`; then `jmp *%r10` |

| AArch64 `setjmp`: musl and velc (same order and instruction) | AArch64 `longjmp`: musl and raw velc resume |
|---|---|
| `stp x19,x20,[x0,#0]` | `ldp x19,x20,[x0,#0]` on both |
| `stp x21,x22,[x0,#16]` | `ldp x21,x22,[x0,#16]` on both |
| `stp x23,x24,[x0,#32]` | `ldp x23,x24,[x0,#32]` on both |
| `stp x25,x26,[x0,#48]` | `ldp x25,x26,[x0,#48]` on both |
| `stp x27,x28,[x0,#64]` | `ldp x27,x28,[x0,#64]` on both |
| `stp x29,x30,[x0,#80]` | `ldp x29,x30,[x0,#80]` on both |
| `mov x2,sp`; `str x2,[x0,#104]` | `ldr x2,[x0,#104]`; `mov sp,x2` on both |
| `stp d8,d9,[x0,#112]` | `ldp d8,d9,[x0,#112]` on both |
| `stp d10,d11,[x0,#128]` | `ldp d10,d11,[x0,#128]` on both |
| `stp d12,d13,[x0,#144]` | `ldp d12,d13,[x0,#144]` on both |
| `stp d14,d15,[x0,#160]` | `ldp d14,d15,[x0,#160]` on both |
| `mov x0,#0` | musl `cmp w1,#0`; `csinc w0,w1,wzr,ne`; velc `mov w0,w1` with normalization in its caller |
| `ret` | musl `br x30`; velc `ret` to the same restored x30 |

These symbols have zero ELF sizes, so the check supplies a fixed span and
must decode through the unconditional terminal transfer (43/36 bytes on
x86-64, 56/56 on AArch64). It checks the two `setjmp` aliases land at the
same location, with the usual ELF mapping, alignment and relocation checks.
The machine model checks all 64-bit saved register and pre-buffer word values
and all buffer addresses with a representable frame. Z3 checks the complete
word image, and separately requires that every decoded eight-byte load or
store (two per ARM pair) names only a defined context slot. AArch64 therefore
leaves the hole at 96 and any signal-mask extension untouched. x86-64 capture
reads its disjoint return slot; the saved SP is its entry SP plus eight.
AArch64 capture keeps SP and uses the incoming x30. With the respective entry
alignments the saved continuation SP is 16-byte-aligned. Resume restores that
SP and PC from the corresponding fields, does no writes, and passes through
the supplied low 32-bit result. The x86-64 capture changes arithmetic flags;
its resume uses only MOV/JMP and does not restore prior flags. AArch64 keeps
NZCV in these entry ranges and saves only the low 64 bits of V8–V15, as AAPCS
requires. No cancellation window is in these ranges.

A same-thread live context and valid (including disjoint) buffer and return
slot are premises. The Rust `longjmp` call to the shim, emitted argument
normalization, `sigsetjmp`/`siglongjmp`, signal-mask handling, and unwind
metadata are not checked here. The wrong slot mutations must give SAT in
capture and resume and fail the SHA-256 gate on the changed artifact. On
x86-64 an additional capture mutant stores raw RSP at offset 48 instead of the
LEA result RSP+8. Raw entry RSP and the post-return value are tracked
separately, so that mutant must give SAT independently of the hash.

## Signal-jump entries

```sh
python3 verification/asm/sigjump.py x86_64 target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/sigjump.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

The checked spans are 93/44 bytes of `sigsetjmp` and the 5/4-byte
`siglongjmp` tail branch, from `crates/velc-c/src/jump*.S`. The archive check
resolves the three `sigsetjmp` relocations and the `siglongjmp` relocation to
exact definitions. It accepts the splitter's hidden anchor for the local
capture only if that anchor denotes the exact `setjmp` section and offset.
The DSO check instead resolves all four encoded branches to their actual
file-backed executable targets. It also checks both spellings of
`sigsetjmp` refer to the same entry. Only the verified displacements are
cleared for the canonical hash.

The reference is musl 1.2.6 `src/signal/{x86_64,aarch64}/sigsetjmp.s`.
On x86-64 both test the no-mask flag first. Only musl's jump stub is at
the end.
The nonzero path uses a different capture sequence:

| x86-64 musl | x86-64 velc |
|---|---|
| `test %esi,%esi`; `jz` no-mask stub | same TEST; `jz` directly to local plain `setjmp` |
| `popq 64(%rdi)` | read `(%rsp)` into RCX and store it to 64 without changing RSP |
| `mov %rbx,80(%rdi)` | same store |
| `mov %rdi,%rbx` | `mov %rdi,(%rdi)` makes the buffer address the **saved** RBX, without changing live RBX |
| `call setjmp@PLT` | inline the seven plain capture moves through the saved RSP; put the local continuation from RIP-relative LEA into offset 56 |
| no separate first transfer | `xor %esi,%esi`; tail-jump to the helper with the caller's original return slot |
| `pushq 64(%rbx)` | on resume, load offset 64 into R10 and push R10 after restoring RBX |
| `mov %rbx,%rdi`; `mov %eax,%esi` | same moves |
| `mov 80(%rbx),%rbx` | same load |
| `jmp __sigsetjmp_tail` | same tail jump |
| no-mask stub `jmp setjmp@PLT` | already taken directly by the conditional branch |

| AArch64 musl | AArch64 velc |
|---|---|
| `cbz x1,setjmp` | `cbnz w1,save`; fallthrough `b` to plain `setjmp` |
| `str x30,[x0,#176]` | same |
| `str x19,[x0,#192]` | same |
| `mov x19,x0` | same |
| `bl setjmp` | call the same local capture entry |
| `mov w1,w0` | same |
| `mov x0,x19` | same |
| `ldr x30,[x0,#176]` | same |
| `ldr x19,[x0,#192]` | same |
| `b __sigsetjmp_tail` | same |

Musl's `src/signal/siglongjmp.c` simply forwards its two arguments to
`longjmp`. The velc assembly is one `jmp` or `b` that forwards them without
making another stack frame. The emitted `longjmp` normalization itself is
not within these spans; the raw resume's normalized input comes from that
separate contract.

The queries cover every 32-bit save flag and nonzero resume value, and all
word values and addresses subject to a live nonwrapping context and ABI
stack alignment. The zero-flag route reaches the checked plain capture with
no signal-mask work. The nonzero route saves the exact continuation image,
leaves the mask word for `__sigsetjmp_tail`, and calls it on the first side
with zero. Resume restores the buffer argument, original RBX or X19, return
PC, and the nonzero result argument for the helper. It passes the original
stack alignment to the helper. x86-64 only rewrites the original, disjoint
return slot on resume, changes arithmetic flags on capture, and does not save
flags; AArch64 touches no stack memory and these instructions do not change
NZCV. The other saved registers follow the plain capture/resume proof.
There is no cancellation window. The helper's register preservation, return
value and signal-mask operation, and a still-live same-thread context at
resume, are premises, not kernel properties of this check.

Wrong no-mask branch, context store or continuation, saved return-PC load,
and result-argument register must match their full expected SAT/UNSAT vectors.
The AArch64 wrong store and wrong argument each affect capture and resume.
The same wrong bytes must fail the DSO hash. For each linked JMP, B, BL or
conditional branch with a checked external target, a separate displacement
mutation must fail branch resolution before hashing. An extra same-name
archive index row must fail before modeling, even if the correct row remains.

## Variadic `execl`, `execle`, and `execlp` entry adapters

```sh
python3 verification/asm/exec_variadic.py ARCH ARCHIVE LIBC_DSO --z3 "$VERUS_DIR/z3"
```

The entries in `crates/velc-execpath/src/variadic.rs` implement the ABI
handoff expected by `lane` and `__velc_exec_list`. The reference is musl
1.2.6 `src/process/{execl,execle,execlp}.c`, not an assembly port: each
starts `va_list` after `argv0`, scans the variadic pointers up to the null,
and passes that vector to `execv`, `execve`, or `execvp`, respectively.
`execle` takes `envp` from the pointer following the null. Velc passes mode
0, 1, or 2 and the two ABI argument windows to its common helper instead.
The check ends at that helper's ABI: it does not prove the helper's scan,
readability of caller data, allocation, `exec` behavior, or CFI unwinding.

| Operation | x86-64 | AArch64 |
| --- | --- | --- |
| Select mode and enter shared code | XOR or MOV EAX; JMP | MOV W9; B |
| Reserve frame and save variadic registers | SUB RSP,40; four MOVs for RDX,RCX,R8,R9 | pre-indexed STP X29,X30 at SP-64; MOV X29,SP; three STPs for X2–X7 |
| Pass windows and mode | LEA RCX,[RSP+48]; MOV RDX,RSP; MOV R8D,EAX | ADD X2,SP,16; ADD X3,SP,64; MOV W4,W9 |
| Invoke helper, restore and return | CALL; ADD RSP,40; RET | BL; post-indexed LDP X29,X30, incrementing SP by 64; RET |

The path and `argv0` registers are untouched before the call. Z3 checks
all register bit patterns and non-wrapping stack pointers satisfying the
entry ABI and room for the frame. The spill array preserves register order,
the overflow window starts at incoming RSP+8 or incoming SP, and the call
uses a 16-byte-aligned pre-call stack. The x86-64 adapter writes only four
spill slots and the CALL return slot in the 48 bytes below incoming RSP;
RET uses the untouched incoming return slot. AArch64 writes only its 64-byte
frame, restores X29 and the incoming return PC from the saved pair, and
restores SP. The helper is assumed C-ABI conforming, including preserving
its caller's save area and supplying the return value. Arithmetic flags
are scratch on x86-64; the AArch64 adapter, excluding the helper, preserves
NZCV. No cancellation window is introduced by the adapter.

SHA-256 covers three public entries (7/10/10 bytes or three 8-byte entries)
and the 44-byte shared adapter. Fields are normalized only after binding
archive relocations (strong undefined references and unique indexed
executable definitions) or resolving dynamic exports and each linked branch
into executable file-backed spans. Wrong spill, overflow pointer, and mode
are SAT and fail the byte pins. The metadata controls change the archive
index, weaken each archive reference, or move each DSO export. Four further
controls independently redirect each linked branch or call. The check does
not model the loader's dynamic symbol lookup.

## Variadic stdio, scan, diagnostics and syslog entries

`stdio_variadic.py ARCH ARCHIVE INTERPRETER --z3 Z3` checks the 22 entries
in `velc-stdio/src/va_entry*.S` and `velc-scan/src/entry*.S` (including
`strfmon[_l]` and `err*`/`warn*`). It checks all four x86-64 profiles and
both SDK surfaces on AArch64. The archive checks the sole index for each
entry, the six `__isoc99_*scanf` variadic aliases and the v-entry, and the
single relocation each entry uses. The linked check ties the public exports
and aliases to their executable spans and checks the actual call targets.
Only the checked linked call displacement is canonicalized before hashing
an entire entry; the archive's relocation field is already canonical.
This checks the ELF export table, not dynamic-loader symbol lookup.
There are six distinct bodies on x86-64, four on AArch64.

The musl 1.2.6 references are C, not handwritten instructions: the named
wrappers in `src/stdio/`, the four variadic entries in `src/legacy/err.c`,
`src/misc/syslog.c:syslog`, and `src/locale/strfmon.c:strfmon{,_l}`.
Their `va_start`, call and `va_end` give the following correspondence:

| Step | x86-64 emitted instructions | AArch64 emitted instructions |
|---|---|---|
| Reserve aligned frame | `sub rsp,216` (88 for narrow scan) | `stp x29,x30,[sp,#-240]!`; `mov x29,sp` |
| Capture register arguments | Six GPR `mov` stores and eight `movaps` saves; narrow scan stores only unnamed GPRs, since results are passed as pointers even for floating conversions | Four `stp` GPR pairs and four `stp` Q-register pairs |
| `va_start` | Two `mov` immediates for GP/FP offsets, `lea`/`mov` for the first caller stack argument, `mov` of the register-save base | Two `add` instructions compute overflow and vector-top; `stp` saves them; two `movn` write the initial negative offsets; `str` saves GP-top, `stp` writes the two 32-bit offsets |
| Call v-entry with unchanged named arguments | `lea` passes the cursor in the next GP register; `call` resolves to the matching v-entry | `add` passes the cursor in the next X register; `bl` resolves to the matching v-entry |
| `va_end` and return | `add rsp,216` (88 for narrow scan), `ret` | `ldp x29,x30,[sp],#240`, `ret` |

Musl's `printf` calls `vfprintf(stdout, ...)` directly; this adapter goes
through velc's `vprintf`. Both monetary entries in musl call `vstrfmon_l`,
with `CURRENT_LOCALE` supplied for `strfmon`; velc uses separate helpers.
Musl syslog calls its local `__vsyslog`; velc calls `__velc_vsyslog`. Musl's
`err`/`errx` call nonreturning helpers; the checked epilogue is conditional on
a helper returning. Cursor consumption, output/cancellation in the helpers,
interposed static v-entries, unwinding, and their return/termination behavior
are not part of this check.

For arbitrary argument registers and representable caller stacks, the
straight-line queries compare each reachable GP and vector-save slot with
its ABI register, and compare the initial offsets, first overflow pointer
and cursor argument with the ABI. The x86-64 narrow scans' FP field (304)
is not the SysV `va_start` offset and their pointer-only helper does not
read it. The model compares it independently as an implementation literal,
and the hash also pins it. The SysV entry stack is 8 mod 16 and the
first overflow word follows the return address. AAPCS64 starts aligned and
uses the incoming SP for overflow. The only adapter writes are within the
216/88-byte x86-64 frame plus the call's return word, or the 240-byte Arm frame.
The SMT frame queries check the restoration of SP and, on Arm, the saved
x29/x30 pair. By the decoded instruction whitelist, a normal return also
leaves the result and other callee-saved registers intact. x86-64 changes
arithmetic flags, not DF; Arm's instructions preserve NZCV, but the helper
may clobber it. The adapters introduce no deferred cancellation point.
The helper must respect its ABI and leave the caller's save/return slots intact.

The entry premise alone must be SAT for every template. The wrong initial
GP offset, GP or vector spill, overflow pointer, cursor argument register,
call alignment and narrow implementation literal must each separately violate
its named clause (SAT) and fail SHA-256. A duplicate archive index, weak archive call reference,
moved export, moved variadic alias and each redirected linked call must
also be refused.

## Standalone clone trampoline

```sh
python3 verification/asm/clone_raw.py ARCH ARCHIVE DSO --z3 "$VERUS_DIR/z3"
```

Checks `__velc_clone_raw` in the standalone archive and interpreter (57
x86-64 bytes, 68 AArch64 bytes), not the separate pthread launcher in
`velc-thread_unit`. Reference: musl 1.2.6 `src/thread/{x86_64,aarch64}/clone.s`.
The groups list the instructions in each source's execution order.

| x86-64 musl | velc |
|---|---|
| `xor eax,eax; mov al,56; mov r11,rdi` | `and rsi,-16; sub rsi,16; mov [rsi],rdi; mov [rsi+8],rcx` |
| `mov rdi,rdx; mov rdx,r8; mov r8,r9; mov r10,[rsp+8]` | same except `mov edi,edx` for the flags `int` |
| `mov r9,r11; and rsi,-16; sub rsi,8; mov [rsi],rcx` | `mov eax,56`; function already on child stack instead of R9 |
| `syscall; test eax,eax; jnz parent` | `syscall; test eax,eax; jz child`; parent `ret` immediately |
| `xor ebp,ebp; pop rdi; call r9` | `xor ebp,ebp; pop rax; pop rdi; call rax` |
| `mov edi,eax; xor eax,eax; mov al,60; syscall; hlt; parent: ret` | `mov edi,eax; mov eax,60; syscall; ud2` |

| AArch64 musl | velc |
|---|---|
| `and x1,x1,#-16; stp x0,x3,[x1,#-16]!` | same |
| `uxtw x0,w2; mov x2,x4; mov x3,x5; mov x4,x6` | `mov w0,w2` zero-extends instead, other three identical |
| `mov x8,#220; svc #0; cbz x0,child; ret` | same |
| `mov x29,#0; ldp x1,x0,[sp],#16; blr x1` | also sets X30 to zero before the pair load; BLR then sets the link |
| `mov x8,#93; svc #0` | same, followed by `brk #1` if exit returns |

The fixed operand checks enforce the ABI-to-kernel register permutation:
32-bit flags, adjusted child SP, parent TID, child TID, TLS on x86-64; TLS
before child TID on AArch64. The SMT query checks every representable stack
argument with at least 16 bytes below its aligned top and every sign-extended
Linux 32-bit clone result. It checks syscall numbers, the zero-result child
branch, both saved and reloaded words, and the callback SP (top−8 on x86-64,
16-byte-aligned top on AArch64). Only `[top−16,top)` is written by the
trampoline, including the x86-64 callback return word. The parent path does
not change SP before its ordinary return or write callee-saved registers;
x86-64 arithmetic flags and syscall scratch RCX/R11 are clobbered. AArch64
before the callback uses flag-neutral instructions (excluding kernel effects).
There is no cancellation window. Premises: Linux supplies the selected stack
on the zero result and preserves the saved child words and parent continuation;
stack and syscall pointer arguments are valid and their writes do not alias the
trampoline saves; the callback obeys its ABI. Kernel, callback and public clone
wrapper effects are not modeled. Changed spill/update, clone syscall number
and branch displacement must give SAT and fail the actual artifact hash.

## Pthread clone launcher

```sh
python3 verification/asm/thread_launch.py ARCH ARCHIVE DSO --z3 "$VERUS_DIR/z3"
```

Checks `__velc_thread_launch` (28/52 bytes) in the archive and interpreter.
The related musl 1.2.6 implementations are `src/thread/{x86_64,aarch64}/clone.s`.
Musl's trampoline accepts an arbitrary callback; velc's pthread-specific
entry takes syscall-shaped arguments and starts one fixed helper.

| CPU | Musl instructions in order | Velc instructions in order |
|---|---|---|
| x86-64 | `xor eax,eax`; `mov al,56`; `mov r11,rdi`; `mov rdi,rdx`; `mov rdx,r8`; `mov r8,r9`; `mov r10,[rsp+8]`; `mov r9,r11`; `and rsi,-16`; `sub rsi,8`; `mov [rsi],rcx` | `mov r10,rcx`; `mov eax,56`. Already-shaped flags, child SP, parent TID, child TID, and TLS (the record). No child stack store before clone. |
| x86-64 | `syscall`; `test eax,eax`; `jnz parent`; `xor ebp,ebp`; `pop rdi`; `call r9`; `mov edi,eax`; `xor eax,eax`; `mov al,60`; `syscall`; `hlt`; parent `ret` | `syscall`; `test rax,rax`; `jz child`; `ret`; child `xor ebp,ebp`; `mov rdi,r8`; `call __velc_child_start`; `ud2` |
| AArch64 | `and x1,x1,#-16`; `stp x0,x3,[x1,#-16]!`; `uxtw x0,w2`; `mov x2,x4`; `mov x3,x5`; `mov x4,x6`; `mov x8,#220` | `mov x9,x4`; `add x10,x4,#2640`; `mov x4,x3`; `mov x3,x10`; `mov x8,#220`. Flags, child SP and parent TID already in X0–X2; X3 receives TLS above the record; X4 receives child TID. |
| AArch64 | `svc #0`; `cbz x0,child`; `ret`; child `mov x29,#0`; `ldp x1,x0,[sp],#16`; `blr x1`; `mov x8,#93`; `svc #0` | `svc #0`; `cbz x0,child`; `ret`; child `mov x29,#0`; `mov x30,#0`; `mov x0,x9`; `bl __velc_child_start`; `brk #1` |

Fixed operands check each shuffle and the parent path without changing its
stack or callee-saved registers. The query checks every raw clone result,
all record values and all initially aligned child stack addresses at least
16: the zero child branch, clone number, TLS displacement and child helper
entry alignment. Only x86-64 CALL writes a user word, at child SP−8. The
returned flags are not preserved on x86-64; AArch64 CBZ preserves NZCV and
BL writes LR. No cancellation window. The Linux stack switch and preservation
of live arguments are premises, as are ownership and availability of stack
space and the helper ABI. Kernel and helper effects are not modeled. Wrong
clone number, child displacement and (AArch64) TLS offset give SAT and fail
the canonical hash. The archive relocation must name a unique executable
child helper in its indexed member. When the helper is in another member,
the relocation must use a strong undefined reference so the linker pulls
that member; the definition itself may be weak. A missing definition or a
weak cross-member reference fails without changing instruction bytes. A
wrong archive addend or linked call target is refused before the relocation
field is masked.

## Detached thread unmap and exit

```sh
python3 verification/asm/unmap_exit.py ARCH ARCHIVE DSO --z3 "$VERUS_DIR/z3"
```

Checks the 65-byte x86-64 and 84-byte AArch64 `__velc_unmap_exit` and the
interior `__unmapself` entry in each archive and linked interpreter. The
musl 1.2.6 references are `src/thread/{x86_64,aarch64}/__unmapself.s`.
Velc adds a prefix before the reference's direct leaf:

| Operation | x86-64 | AArch64 |
|---|---|---|
| Save the input ranges | `mov r8,rdi`; `mov r9,rsi`; `mov r10,rdx`; `mov rsi,rcx` | `mov x9,x0`; `mov x10,x1`; `mov x11,x2`; `mov x12,x3` |
| Disable clear-tid | `xor edi,edi`; `mov eax,218`; `syscall`; `test rax,rax`; `js exit` | `mov x0,#0`; `mov x8,#96`; `svc #0`; `tbnz x0,#63,exit` |
| Optional auxiliary unmap | `test rsi,rsi`; `jz record`; `mov rdi,r10`; `mov eax,11`; `syscall` | `cbz x12,record`; `mov x0,x11`; `mov x1,x12`; `mov x8,#215`; `svc #0` |
| Restore record range | `mov rdi,r8`; `mov rsi,r9` | `mov x0,x9`; `mov x1,x10` |

At `__unmapself`, x86-64 matches musl's `mov eax,11; syscall; xor rdi,rdi;
mov eax,60; syscall`, except using EDI instead of RDI in XOR
(both zero RDI), and adds `ud2` after exit. AArch64 matches
`mov x8,#215; svc #0; mov x8,#93; svc #0` but inserts `mov x0,#0` before
setting the exit syscall number and adds a terminal `brk #1`. Musl AArch64
uses the raw unmap result as the exit argument; velc explicitly uses zero.

There are no user loads, stores, stack changes, calls or returns in either
leaf, even after an unmap failure. The checked operands leave callee-saved
registers untouched; x86 flags and RCX/R11 are clobbered. The AArch64
instructions do not change NZCV before kernel boundaries. There is no
cancellation window. Queries cover all clear-tid syscall results and
auxiliary lengths: a negative result skips both unmaps, a zero auxiliary
length skips only that unmap, and the direct entry reaches the record
unmap independently of the clear-tid result. The kernel's preservation
of the scratch argument registers, signal blocking, ownership, the input
mapping ranges, and effects of the system calls themselves are premises.
Wrong branch displacements and unmap number must give SAT and fail the byte
pin; moving the actual private-entry symbol gives SAT with bytes unchanged.

## Immediate process exit and stack-check failure

`process_exit.py ARCH ARCHIVE INTERPRETER --z3 Z3` checks the complete
`_Exit` and `__stack_chk_fail` spans and their public bindings in the split
archive and interpreter. `__stack_chk_fail_local` must have the same
member, section, ELF value and size as the checked crash entry. Its
archive symbol must be weak and hidden, with exactly one index entry;
its interpreter symbol must be private (linker localization is allowed)
and absent from the dynamic symbol table. The separate `_exit` wrapper
is checked by `exit_thunk.py` up to its call to the pinned `_Exit` entry.

Musl 1.2.6's `src/exit/_Exit.c` makes `exit_group` with the original
`int`, then repeats `exit` with that same status if `exit_group` returns.
The emitted velc steps refine `exit_plan::exit_requests` and that loop:

| Step | x86-64 | AArch64 |
|---|---|---|
| Keep the status | `movsxd rdi,edi` | `sxtw x9,w0` |
| Group request | `mov eax,231`; five `xor` register clears; `syscall` | `mov w8,94`; clear X1–X4; `mov x0,x9`; clear X5; `svc 0` |
| First fallback | alignment NOP; `mov eax,60`; five `xor` register clears; `syscall` | clear X1–X5; `mov x0,x9`; `mov w8,93`; `svc 0` |
| Further fallthrough | short jump back to `mov eax,60` | `b` back to `mov x0,x9` |

The SMT queries check the sign extension for arbitrary incoming register
bits, the two native syscall numbers and the back-edge target. A returning
Linux `syscall` leaves the status in RDI; on Arm a returning `svc` can
replace X0 but preserves X9 and the unused argument registers. Thus the
same proof applies on every fallback step, not just for a finite number
of syscall results. Successful Linux `exit_group` ends the thread group;
successful raw `exit` ends only the calling thread, and ends the process
only if that thread was the last one. If both requests keep returning to
the next instruction, the body retries without returning to its caller;
process termination is not then established. The checked bodies do not
change SP or its alignment, write callee-saved registers or access user
data memory. x86-64 XOR changes
arithmetic flags; `syscall` can clobber RCX and R11. Arm's user-mode
instructions do not change NZCV. There is no deferred cancellation point.

Musl's stack-check failure calls `a_crash`. Its x86-64 instruction is `hlt`;
velc executes `hlt` then `ud2` (plus the emitted trailing `ud2`). The first
instruction raises #GP in user mode. On Arm musl uses the generic
volatile byte store to address zero.
Velc sets X8 to zero, issues `strb wzr,[x8]`, then has two `brk #1` instructions.
The SMT check verifies that the only attempted write is a zero byte at
address zero. If zero is unmapped the store faults; if it is mapped and the
store succeeds, the next instruction traps instead. These exceptions
are not a proof of signal delivery, fatal default disposition or process
death, for example when a handler or tracer intervenes. Neither crash
body accesses the stack, changes its alignment, writes a callee-saved
register, changes condition flags before the exception or adds a
cancellation point.

Wrong group or thread number and wrong status extension must give SAT
and fail SHA-256. The MOV-RDI and UXTW mutants change only the upper 32
bits of the raw request; they need not change Linux's exit status. The
wrong x86-64 edge fails the exact-target clause; the wrong Arm edge skips
the X0 restore at +56 and fails both exact-target and retry-status
clauses. A wrong Arm fallback source also changes the raw status.
Replacing x86-64 `hlt` with a NOP or moving the Arm byte store to address
one must likewise give SAT and fail the hash. Moved public exports, extra
index entries, a moved alias, a public static alias and an unwanted
alias-named dynamic row fail independently with unchanged code. Truncating
the dynamic symbol section before that row, or injecting a GNU bucket
outside the verified symbol count, also fails with unchanged code.

### The `_exit` call boundary

Musl 1.2.6 `src/exit/_exit.c` passes the unchanged status to `_Exit`.
The velc x86-64 wrapper pushes RAX and calls through a RIP-relative GOT
slot. The pushed word and return address are the only writes, within the
16 bytes below entry SP; the callee's SP is 8 mod 16 as required. The Arm
wrapper stores X29/X30 at SP-16, sets X29 to that frame and uses `BL` to
call with 16-byte SP alignment. Both pass the same input register, preserve
condition flags, save any overwritten callee-saved register, and add no
cancellation point. No restoration is expected because `_Exit` does not
return to the wrapper.

In the split archive the call relocation must name the indexed `_Exit`
provider: `R_X86_64_GOTPCREL` with addend -4 or `R_AARCH64_CALL26` with
addend 0. The archive proof assumes normal linker handling of that reference.
The interpreter's Arm branch must land at the exact `_Exit` virtual entry.
On x86-64 the computed GOT slot must be file-backed and writable at
relocation time; its sole overlapping write in the mapped `DT_RELA`
stream must be `R_X86_64_RELATIVE` with the checked `_Exit` address as
addend. Other relocation streams are refused. The correct edit of this
slot by the loader is a premise. Only after these checks is the call
field normalized for the pin. Wrong frame instructions, a shifted Arm
branch or x86 slot, and wrong relocation addends are refused, and the
public archive index and DSO binding have separate controls.

## Floating-point environment, rounding-mode and exception-flag accessors

`fenv.py ARCH ARCHIVE INTERPRETER --z3 Z3` binds and decodes the full
`fegetenv`, `fesetenv`, `fegetround`, `fesetround`, `feclearexcept`,
`feraiseexcept` and `fetestexcept` bodies. The
specified FP register reads, transfers and writes are ISA premises;
QF_BV checks below are on their operands and effects at the instruction
boundary, not an execution of the FPU or a proof about faults or signals.

| Operation | x86-64 velc versus musl 1.2.6 | AArch64 velc versus musl 1.2.6 |
|---|---|---|
| Get environment | Both `FNSTENV [env]`, `STMXCSR [env+28]`; move zero into the integer result using XOR (before saves in musl, after in velc). | Both `MRS FPCR`, `MRS FPSR`, `STP` low words at offsets 0 and 4; velc first saves X0 in X8, then zeroes W0. |
| Set environment | Musl increments the argument, branches on zero and builds the default with pushes. Velc builds the same default in its red zone, then compares with -1 and uses CMOVNE. Both use `FLDENV` and `LDMXCSR` on the selected image. | Both compare the input with -1, otherwise load both words with `LDP`, and issue `MSR FPCR` then `MSR FPSR`. Musl zeroes its input values before the test and joins the paths; velc has a separate zero-default return path. |
| Get rounding | Both `STMXCSR`, shift by 3 and mask `0xc00`; musl uses push/pop, velc a four-byte red-zone slot. | Both read FPCR and `AND` W0 with `0xc00000`; musl reads into X0, velc into X8 first. |
| Set rounding | Musl's C wrapper checks the four modes before its assembly clears and sets the rounding bits in the x87 control word and MXCSR. Velc first reads both control registers into red-zone slots, then validates with ROL/CMP/JA and applies the same masked updates with AND/OR, FLDCW and LDMXCSR. | The check is in musl's C wrapper and velc's TST/branch. Both replace the FPCR rounding field and leave FPSR alone. Musl's BIC/ORR use W registers; velc preserves the upper FPCR bits in X registers as well as its defined low bits. |
| Clear flags | Both mask the argument with 63, issue `FNCLEX` only if a selected x87 flag is set, and write MXCSR only if a selected flag is set in either unit; the x87 flags that stay are first moved to MXCSR. Musl works on the red-zone word in place, velc in registers. | Musl masks the argument with 31 and uses BIC on the W register, so the upper FPSR half is written as zero; velc uses ORN, SXTW and AND on the X register and keeps it. |
| Raise flags | Both OR the argument, masked with 63, into MXCSR only. | Both OR the argument, masked with 31, into FPSR; musl on the W register, velc on the X register. |
| Test flags | Both return the masked union of MXCSR and the x87 status word; musl masks the argument first, velc the result. | Both return the masked FPSR; musl masks the argument first, velc the result. |

The queries check the store/read offsets and word order, default image,
field extraction, accepted mode set and non-rounding-bit preservation.
For the flags they check that clearing leaves exactly the unselected ones of
the union that C sees, that raising adds exactly the selected ones, that
testing returns exactly the selected ones that are set, and that the other
bits of MXCSR or FPSR stay. `FNCLEX` is modeled as clearing the six x87 flags;
that it also clears the busy, summary and stack-fault bits is the same in musl.
They range over all bit patterns in the modeled register words, mode and
environment fields; there is no sampling. Input/output objects and the
red zone must be valid and disjoint from the return state. Loading an
invalid environment, hardware treatment of reserved bits and exception
delivery are not modeled. In particular, `FNSTENV` also masks x87
exceptions after saving the old state on x86-64; musl uses the same
instruction, so this check does not assert a preservation property for
the live x87 control word.

There are no calls, callee-saved general register writes, changes to SP
alignment or deferred cancellation points. The x86-64 bodies write only
32 output bytes for `fegetenv` or the decoded red-zone slots (at most 32
bytes below SP) in the other functions. Arm writes only the eight
output bytes of `fegetenv`; the other bodies use no stack. x86 XOR, integer
shifts, comparisons and masks can change arithmetic flags; Arm CMN and
TST change NZCV in `fesetenv` and `fesetround`. Mutants move the MXCSR store or alter the
default control word on x86, swap the environment fields on Arm, or
change the rounding extraction/update mask. For the flags they widen or
narrow the mask by one bit and, on x86, lose one flag on its way from the
x87 status word to MXCSR. Each gives SAT and fails the
pin. Archive index and interpreter export controls run independently.

## Non-cancelling read, write and close

`plain_io.py ARCH ARCHIVE INTERPRETER --z3 Z3` checks the complete spans of
`__velc_read_plain`, `__velc_write_plain` and `__velc_close_plain`. Each
span is SHA-256-pinned, and each archive index must select only the checked
provider. The archive symbols must be strong and hidden. In the interpreter
their static symbols must be local or hidden, and no dynamic symbol may have
their name; the extent of that scan is tied to the hash tables as for the
crash alias above. Unchanged code is refused when the static symbol becomes
global and default, when the archive index names a second provider, and when
an unrelated dynamic export takes the name.
This checks their bodies, not each caller's choice of entry point.

These hidden bridges are not literal ports of musl's public `read`,
`write` and `close`, which use the cancellation gate. The comparable
pieces are musl 1.2.6's plain `syscall` sites (`__stdio_read.c`,
`__stdio_close.c`), `arch/*/syscall_arch.h` and
`src/internal/syscall_ret.c`; the `close.c` EINTR normalization is shared
with the public close path. The boundary correspondence is:

| Step | x86-64 velc | AArch64 velc |
|---|---|---|
| Number and arguments | XOR EAX for read or MOV EAX for write/close; MOVSXD RDI; zero unused registers | MOV W8; SXTW X0; zero unused registers |
| Kernel transfer | SYSCALL, same ABI as musl | SVC #0, same ABI as musl |
| Close EINTR | CMP RAX,-4; JE to zero result | CMN X0,4; B.NE past zero result |
| Error range | CMP RAX,-4095; JB to unchanged result | CMN X0,4095; B.LO to unchanged result |
| Error result | NEG EAX, read FS:0, store EAX at +52, set RAX to -1 | MRS TPIDR_EL0, NEG W9,W0, set X0 to -1, SUB 2588, STR W9 |

Like musl's plain syscall ABI, the length and buffer stay in the second
and third argument registers for read/write. Musl's helper takes the same
unsigned error-range branch and writes `-r` through `__errno_location()`;
velc computes its own thread-record address inline. The full decoded
paths are compared with `plain.rs` and `raw_checks::wrap_result` for all
64-bit kernel return words and all initial errno values. Linux's transfer
and buffer-access behavior, the live matching TLS record, and a valid
ABI stack are premises. There is one raw syscall, no retry and no deferred
cancellation point in these bodies. No data write is made by user-mode
instructions except the four-byte errno word on the error path and the
x86-64 close's eight-byte RBX spill. Close restores RBX and the entry SP
before RET; other bodies keep SP at entry alignment until RET. There are
no nested calls. x86-64 XOR/CMP/NEG change arithmetic flags and SYSCALL
clobbers RCX/R11; AArch64 CMN changes NZCV. No other callee-saved state is
modified. Read's possible kernel write to the caller's buffer is not
modeled as a user-mode instruction.

Wrong syscall number, error cutoff, errno offset or EINTR decoding must
give SAT and fail the pin. An off-target error branch is refused by the
decoder.

## AArch64 binary128 tail forwards

`quad_forward.py ARCHIVE INTERPRETER` checks the four naked entries. Each
complete body is one `B` instruction. The split archive must index both the
wrapper and its target; the wrapper has exactly one `R_AARCH64_JUMP26`
relocation with zero addend and the required target symbol. In the
interpreter, the signed immediate must reach the exact distinct target
entry, and both public dynamic rows must match the checked instructions.
Only after this check is the linked immediate erased for the SHA-256 pin;
the raw archive instruction is pinned without normalization.

Musl 1.2.6 implements these names in C, not with naked assembly. `ldexpl`
forwards to `scalbnl`, and `nexttowardl` to `nextafterl`. Under the Arm LP64
ABI, its `llrintl` and `lrintl` use the same inexact handling around
`rintl`, with equal-width integer bounds; its `llroundl` and `lroundl`
both convert `roundl` to the same 64-bit ABI result. Velc tails to the
corresponding owner rather than emitting a second conversion body.

For every ABI entry state, `B` preserves all argument and saved registers,
SP and its alignment, LR, NZCV and floating state. It does not read or
write data memory and introduces no cancellation window. This is a
single-instruction contract at the transfer, not a numerical proof of
any target body or a statement about its own side effects. Wrong archive
addends, changed linked displacements, `BL` instead of `B`, and a moved
public export are independently refused.

## Timer callback stack handoff

`timer_context.py ARCH ARCHIVE INTERPRETER --z3 Z3` checks the two
emitted tails containing `callback::begin` in the timer owner and cleanup
in `crates/velc-postimer/src/callback.rs`. Musl 1.2.6's
`src/time/timer_create.c:start` saves a `jmp_buf` with `setjmp` and
`cleanup_fromsig` calls `longjmp` after renewing thread state. There is no
handwritten timer assembly there. The shared effect is resuming the same
owner on an earlier stack; musl resumes inside its signal loop with the
saved nonvolatile context, while velc makes a fresh call to `serve`.

| Transition | x86-64 | AArch64 |
|---|---|---|
| First entry | `lea` addresses the saved-SP slot at RSP+16; `mov` passes RSP as the timer; `mov` stores RSP; `call` enters `serve` | Two `add`s address the timer at SP+8 and its SP slot using X11 (the timer); `mov`/`str` save SP; `bl` enters `serve` |
| Restart | `lea` addresses the slot in RBX's timer; `mov` passes that timer; `mov` reloads RSP; `call` enters `serve` | `add` addresses the slot in X19's timer; `mov` passes that timer; `ldr`/`mov` reload SP; `bl` enters `serve` |
| Unexpected return | two `ud2` instructions | two `brk #1` instructions |

The two x86-64 tails are 20 and 19 bytes; the Arm tails are 28 bytes each.
Their calls must reach the named, sized `serve` function in both artifacts;
only verified call displacements are canonicalized before SHA-256. The
queries range over all representable aligned owner frames and prior stack
word images. Together the store and load give the same SP for both calls;
the timer argument is unchanged. The only data write is the one saved-SP
word inside the owner frame, plus each x86-64 call's return word immediately
below its pre-call RSP. There is no return to the relinquished cleanup frame.
The tails leave the non-stack callee-saved registers and flags alone; BL
sets LR for the new call. Neither tail introduces a deferred cancellation
point. The thread entry and renewal establish deferred mode, not the byte model.

The cutpoint assumes the emitted Rust prologues have established the owner
frame (40 bytes on x86-64, 64 on Arm), X11 on Arm's first entry holds the
timer, and RBX/X19 on restart holds the same live timer after renewal. The
saved word survives until restart, and the owner stack has space for `serve`.
On restart, the old `serve`, exit and cleanup frames are abandoned below
that owner frame. The caller must ensure no surviving access to those
frames and no skipped required cleanup. The Rust cancellation protocol,
timer lifetime, renewal and `serve` are not modeled. Wrong save/reload slots
and a bad stack switch must be SAT and fail SHA-256. Each bad linked call,
an ET_REL interpreter substitute and an eight-byte archive relocation
straddling the first byte of the tail must be refused. Controls also check
GOTREL64 and a reserved Arm relocation, and refuse x86-64 TLSGD at the same
preceding relocation site rather than treating it as a four-byte write.

## Linked interpreter entry

```sh
python3 verification/asm/ld_start.py ARCH INTERPRETER --z3 "$VERUS_DIR/z3"
```

Checks the 65/92 bytes of `_dlstart` selected by the interpreter's ELF
entry. Musl 1.2.6 `ldso/dlstart.c` expands the same architecture entry
assembly from `arch/{x86_64,aarch64}/crt_arch.h` as its CRT objects. On
these non-FDPIC targets musl's `_dlstart_c` obtains the load bias from
`AT_BASE` or derives it using `PT_DYNAMIC`; `__dls2` uses the ELF header
later. Velc passes the header explicitly and keeps the three transitions
in assembly.

| Musl x86-64 | Velc x86-64 |
|---|---|
| `xor rbp,rbp`; `mov rdi,rsp` | `xor ebp,ebp`; `mov r12,rsp` |
| `lea rsi,[rip+_DYNAMIC]`; `and rsp,-16` | `and rsp,-16`; LEAs put the header in R13 and PT_DYNAMIC in R14 |
| `call _dlstart_c` | `mov rdi,r13`; `mov rsi,r14`; call relative relocator; `mov rdi,r12`; `mov rsi,r13`; `mov rdx,r14`; call symbols stage; `mov rdi,r12`; call run stage; `mov rsp,rdx`; `xor edx,edx`; `xor ebp,ebp`; `jmp rax` |

| Musl AArch64 | Velc AArch64 |
|---|---|
| `mov x29,#0`; `mov x30,#0`; `mov x0,sp` | same zeroing; `mov x19,sp` |
| ADRP/ADD `_DYNAMIC` in X1; `and sp,x0,#-16` | `and sp,x19,#-16`; ADRP/ADD header in X20 and PT_DYNAMIC in X21 |
| `b _dlstart_c` | `mov x0,x20`; `mov x1,x21`; BL relative relocator; `mov x0,x19`; `mov x1,x20`; `mov x2,x21`; BL symbols stage; `mov x0,x19`; BL run stage; `mov x16,x0`; `mov sp,x1`; zero X0/X29/X30; `br x16` |

The linked address immediates must match the mapped ELF header and dynamic
segment; each branch must reach the executable helper entry. The three
C calls use an ABI-aligned stack; only the x86 CALL return slot is a user
write by the stub. The raw initial SP is separate from the aligned call SP.
The stub forwards the returned program SP exactly, without assuming its
alignment. R12–R14 or X19–X21 hold the initial
arguments across calls under the C ABI; the entry stub itself is not a C
callee. x86 clears the process frame pointer and finalizer register; Arm
clears X0 and both frame and link registers before the transfer. x86 XOR
changes flags; Arm's stub leaves NZCV unchanged apart from helper effects.
No cancellation window. The helper effects, writable stack, page-aligned
ELF load bias, returned program stack/entry and kernel transitions are
premises, not modeled. Wrong stack mask and wrong program SP source give
SAT; each changed linked pointer or call is refused before canonical
hashing, and each changed stack operand fails the hash.

## Shipped startup objects

```sh
python3 verification/asm/startup.py ARCH LIBDIR --z3 "$VERUS_DIR/z3"
```

Checks `_start` in `crt1.o`, `rcrt1.o` and `Scrt1.o`, plus the optional
init/fini trampolines in the two static objects. This binds the relocatable
SDK objects, not already linked application entries or the interpreter's
own entry. Musl 1.2.6 references: `arch/{x86_64,aarch64}/crt_arch.h`,
`crt/{crt1,Scrt1,rcrt1}.c`. Musl uses the same entry assembly in all three
objects, and `Scrt1.c` includes `crt1.c`; velc uses distinct entry sequences.

| Musl x86-64, in order | Velc `crt1.o` | Velc `rcrt1.o` | Velc `Scrt1.o` |
|---|---|---|---|
| `xor rbp,rbp` | `xor ebp,ebp` (also zeros RBP) | same as velc static | same; also `xor r9d,r9d` |
| `mov rdi,rsp` | same | `mov r12,rsp` | `mov r8,[GOT(fini)]`; `mov rcx,[GOT(init)]`; `mov esi,[rsp]`; `lea rdx,[rsp+8]` |
| `lea rsi,[rip+_DYNAMIC]`; `and rsp,-16` | mask SP, then `lea rsi,[rip+main]` | mask SP, then `lea rdi,[rip+__ehdr_start]` | `lea rdi,[rip+main]`; mask SP |
| `call _start_c` | `call __velc_start`; `ud2` | `call __velc_relocate`; `test al,al`; `jz` exit; `mov rdi,r12`; LEA header into RSI and main into RDX; call `__velc_start_pie`; exit sets EDI=127, EAX=231, `syscall`; `ud2` | indirect GOT call to `__libc_start_main`; `ud2` |

| Musl AArch64, in order | Velc `crt1.o` | Velc `rcrt1.o` | Velc `Scrt1.o` |
|---|---|---|---|
| `mov x29,#0`; `mov x30,#0` | identical | identical | identical |
| `mov x0,sp`; `adrp x1,_DYNAMIC`; `add x1,x1,:lo12:_DYNAMIC`; `and sp,x0,#-16` | capture and mask SP first, then ADRP/ADD main in X1 | capture SP in X19; mask SP; ADRP/ADD header in X0 | capture SP in X9; mask SP; `ldr x1,[x9]`; `add x2,x9,#8`; ADRP/ADD main in X0 |
| `b _start_c` | `bl __velc_start`; `brk #1` | `bl __velc_relocate`; `tst w0,#0xff`; `b.eq` exit; `mov x0,x19`; ADRP/ADD header in X1, main in X2; BL `__velc_start_pie`; exit sets X0=127, X8=94, `svc #0`; `brk #1` | GOT ADRP/LDR pairs for init, fini into X3/X4; `mov x5,#0`; GOT ADRP/LDR start function into X16; `blr x16`; `udf #0` |

Musl's C startup obtains init/fini through weak references. Velc's static
objects instead provide short wrappers: x86-64 GOT `mov` into RAX, `test`,
`je` over `jmp rax`, `ret`; AArch64 GOT ADRP/LDR into X16, `cbz` over
`br x16`, `ret`. They change only a caller-saved GPR and on x86 arithmetic
flags; the tail call retains the caller's stack and return address.

The expected instruction operands and relocation fields bind each argument
and call, with exact addends and expected symbol bindings, including the
hidden self-relocation targets and weak hooks. This is before final link
relaxation and assumes the named symbols are resolved correctly. For all
entry SP values at least 16 the queries check alignment and, on x86-64,
the alignment and placement of the eight-byte CALL slot below entry SP.
Dynamic argv is entry SP+8; argc comes from the initial stack word (the C
argument uses its low 32 bits). In the PIE case the failed relocation
branch must go to exit for a zero result. There is no GOT access before
calling the relocator; its correctness and ordinary C ABI are premises.
The startup assembly has no other stack or data writes. AArch64 BL/BLR set
LR; x86 arithmetic flags and AArch64 NZCV from TST are not preserved.
There is no cancellation window. Mutants change static alignment, the PIE
reject destination, dynamic argv displacement or optional return-branch
target; each must give SAT and fail the artifact hash. A wrong relocation
addend with unchanged code bytes must fail separately.

## TLS descriptor resolvers

```sh
python3 verification/asm/tlsdesc.py x86_64 target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/tlsdesc.py aarch64 "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

`crates/velc-ldso/src/tlsdesc_*.S` is linked into the interpreter, not the
static archive or hosted primitive DSO. The two references are musl 1.2.6
`src/ldso/{x86_64,aarch64}/tlsdesc.s`. Both static bodies are instruction-for-
instruction identical to musl: x86-64 `mov 8(%rax),%rax; ret` or AArch64
`ldr x0,[x0,#8]; ret`. There is no data write and only the result register
changes (plus the normal x86-64 return-address pop).

The dynamic descriptor formats differ. Musl reads its DTV, where the module
already has an image. Velc's argument record has an inline slot displacement,
module id and in-block offset at 0, 8 and 16; first use may call a helper.

| x86-64 reference operation, in order | velc operation |
|---|---|
| `mov 8(%rax),%rax` | same: load descriptor argument |
| `push %rdx` | same |
| `mov %fs:8,%rdx` | `mov (%rax),%rdx`; `test %rdx,%rdx`; `jz` cold: load inline displacement |
| `push %rcx`; `mov (%rax),%rcx`; `mov 8(%rax),%rax` | no RCX spill on warm path; `mov %fs:(%rdx),%rdx`; `test %rdx,%rdx`; `jz` cold |
| `add (%rdx,%rcx,8),%rax`; `pop %rcx` | `add 16(%rax),%rdx`; `mov %rdx,%rax` |
| `sub %fs:0,%rax`; `pop %rdx`; `ret` | same |

| AArch64 reference operation, in order | velc operation |
|---|---|
| `stp x1,x2,[sp,#-16]!` | `stp x1,x2,[sp,#-32]!`; `str x3,[sp,#16]` |
| `mrs x1,tpidr_el0`; `ldr x0,[x0,#8]` | `ldr x1,[x0,#8]`; `ldr x2,[x1]`; `mrs x3,tpidr_el0` |
| `ldp x0,x2,[x0]`; `sub x2,x2,x1` | `cbz x2` cold; `ldr x0,[x3,x2]`; `cbz x0` cold |
| `ldr x1,[x1,#-8]`; `ldr x1,[x1,x0,lsl #3]` | `ldr x2,[x1,#16]` |
| `add x0,x1,x2` | `add x0,x0,x2`; `sub x0,x0,x3` |
| `ldp x1,x2,[sp],#16`; `ret` | `ldr x3,[sp,#16]`; `ldp x1,x2,[sp],#32`; `ret` |

Neither musl assembly has a cold call. For velc, the cold x86-64 sequence
pushes RBP (then anchors it to SP), RCX, RSI, RDI and R8–R11; allocates and
aligns the XMM frame; saves each XMM0–15 with MOVAPS; moves the descriptor
argument to RDI and calls `__velc_tlsdesc_create`. It reloads each XMM and
scratch GPR, subtracts FS:0 from the result, restores SP from RBP, pops RBP
and RDX, and returns. The AArch64 sequence allocates another 656 bytes;
saves pairs of X4–X18, the thread pointer, X29/X30 and all Q0–Q31; saves NZCV
through X2; moves the descriptor argument to X0 and calls the same helper.
It restores NZCV, then the vector and GPR pairs, releases the extra frame,
subtracts the restored thread pointer, and restores the original X3, X1/X2
and SP before returning. The decoder reads each spill/reload's size, register
and effective slot, not just its mnemonic or total frame size.

The interpreter check establishes executable spans, validates where the
cold call resolves, and hashes the full static body and the full dynamic body
with only that verified displacement canonicalized (5/339 bytes on x86-64,
8/304 on AArch64). The offset queries use arbitrary stable 64-bit memory
words. They check the descriptor and slot addresses, the two cold tests,
helper argument, and the warm result `image + offset - TP` (modulo 2^64).
The cold result is the helper result minus TP. The frame query checks every
spill is in bounds and disjoint, each reload names its own width and slot,
and that SP is restored and the helper transition is aligned. The x86-64 bound
is 351 bytes below entry SP, including the CALL return word, for any incoming
SP alignment. AArch64 requires incoming 16-byte alignment and uses 688 bytes.
Only stack slots are written by the assembly. There is no cancellation window.

The model relies on the helper's C ABI for the unsaved callee-saved GPRs,
its balanced stack use and preservation of the resolver's spill area. On
x86-64 it assumes the helper does not use x87 or modify the upper vector
state; the assembly preserves the low 128-bit XMMs, not arbitrary extension
state. Arithmetic flags are not preserved there. AArch64 keeps NZCV and all
128-bit Q registers, not scalable extension state. Correctness of the
helper, dynamic TLS allocation, descriptor publication, and ordinary accessible
thread memory are premises. The stable descriptor and TLS input locations do
not overlap the resolver's stack writes. On x86-64, FS:0 contains the FS
base, so subtracting that word gives a thread-pointer-relative result.
A wrong static offset, warm data offset or cold reload offset must give SAT
in its own query and UNSAT in the other two. The check also rejects the
corresponding changed artifact hashes and a wrong linked helper call.

## Thread errno address and identity syscalls

`tls_identity.py ARCH ARCHIVE INTERPRETER --z3 Z3` checks the complete
public `__errno_location`, `getpid`, `getppid`, `getuid`, `geteuid`, `getgid`
and `getegid` in each native split archive and interpreter. The archive
index and ELF export address must select the exact pinned, relocation-free
function. This does not check dynamic-loader symbol lookup.

`__errno_location` compares with the address that the proved body of
`errno_pointer` computes: the current thread record plus 52. Its contract
`errno_field` names that field only; whose record it is, is not checked here. Musl 1.2.6
`src/errno/__errno_location.c` computes its own `struct pthread` field;
its corresponding `arch/*/pthread_arch.h` supplies the same `fs:0` load
or `mrs ...,tpidr_el0`. Velc does the following:

| CPU | Instructions in order | Thread record premise |
|---|---|---|
| x86-64 | `mov rax,fs:[0]`; `add rax,52`; `ret` | FS:0 is initialized and contains the current record pointer |
| AArch64 | `mrs x8,tpidr_el0`; `sub x0,x8,2588`; `ret` | The current record starts 2640 bytes below TPIDR_EL0 |

The query quantifies over all thread pointer and memory words and checks
both the segment-relative byte address of the x86-64 load and the returned
64-bit pointer arithmetic. It does not prove the thread pointer premises,
allocation, provenance, or any right to the word. The routines
make no data writes; x86-64 `add` changes arithmetic flags, not DF, and
Arm `sub` does not change NZCV.

The six identity wrappers in musl `src/unistd/` and `arch/*/syscall_arch.h`
load the same native syscall numbers and issue `syscall` or `svc 0` with no
operation arguments. Velc's x86-64 bodies first load EAX, then clear EDI,
ESI, EDX and R10D with XOR; the PID pair also clears R8D and R9D. In contrast,
musl's no-argument gate need not clear these registers. On Arm, velc clears
X0, loads W8, then clears X1–X5; musl's gate has only the number operand.
Each emitted body ends with the kernel entry followed by `ret`. The query
checks the syscall number and the emitted zero-operand slots for arbitrary
incoming register values. Kernel result semantics are assumed; the decoded
return leaves the low 32 result bits for C. The kernel's ignored extra
registers are not inputs to these operations.

No body changes a callee-saved register, writes its frame, or introduces
a cancellation point. x86-64 `ret` consumes the original return slot,
`xor` changes arithmetic flags, and `syscall` can clobber RCX/R11. Arm SP
and X30 stay unchanged in user code and its instructions preserve NZCV.
Wrong TLS offsets, each wrong syscall number, and omitted operand zeros
must give SAT. The changed bytes, a duplicate archive index and a moved
public export are refused independently.

## Cancellable syscall assembly gate

```sh
python3 verification/asm/cancel_gate.py x86_64 target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/cancel_gate.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

`__velc_cp_gate` is in `crates/velc-thread/src/gate_{x86_64,aarch64}.S`.
The comparison is with musl 1.2.6 `src/thread/{x86_64,aarch64}/syscall_cp.s`.
The names differ (`__cp_*`, `__syscall_cp_asm`, `__cancel` in musl).

| x86-64 musl | x86-64 velc | Contract effect |
|---|---|---|
| `mov (%rdi),%eax` | same | read pending word |
| `test %eax,%eax` | same | flags, including zero flag, from pending word |
| `jnz __cp_cancel` | `jnz __velc_cp_cancel` | nonzero takes the cancellation tail |
| `mov %rdi,%r11` | absent | velc needs no copy of pending pointer |
| `mov %rsi,%rax` | same | kernel number |
| `mov %rdx,%rdi` | same | kernel argument 1 |
| `mov %rcx,%rsi` | same | kernel argument 2 |
| `mov %r8,%rdx` | same | kernel argument 3 |
| `mov %r9,%r10` | same | kernel argument 4 |
| `mov 8(%rsp),%r8` | same | kernel argument 5 |
| `mov 16(%rsp),%r9` | same | kernel argument 6 |
| `mov %r11,8(%rsp)` | absent | velc does not write the caller's argument slot |
| `syscall` | same | end label is at its successor |
| `ret` | same | keep the result and return to original caller |
| `jmp __cancel` | `jmp __velc_cancel` | tail transfer, with the original return slot |

| AArch64 musl | AArch64 velc | Contract effect |
|---|---|---|
| `ldr w0,[x0]` | same | read pending word |
| `cbnz w0,__cp_cancel` | `cbnz w0,__velc_cp_cancel` | nonzero takes cancellation tail, without changing NZCV |
| `mov x8,x1` | same | kernel number |
| `mov x0,x2` | same | kernel argument 1 |
| `mov x1,x3` | same | kernel argument 2 |
| `mov x2,x4` | same | kernel argument 3 |
| `mov x3,x5` | same | kernel argument 4 |
| `mov x4,x6` | same | kernel argument 5 |
| `mov x5,x7` | same | kernel argument 6 |
| `svc 0` | same | end label is at its successor |
| `ret` | same | keep the result and return through x30 |
| `b __cancel` | `b __velc_cancel` | tail transfer, with original x30 |

Exactly 43 x86-64 or 48 AArch64 bytes. The decoder models the pending-word
branch and syscall argument moves for every pending value and all seven
64-bit input words. In the archive, the ELF check binds the two branch
relocations and the three labels to the instructions. In the linked DSO it
checks the executable file-backed gate span and the three labels in that
span, checks the executable helper entry, and resolves both encoded branches
to the actual targets: the cancel label and `__velc_cancel`. Only the two
verified displacement fields are cleared for the common canonical hash.
For any relative PC in the input
domain, the cancellation window begins at the pending load and ends
*before* the return at the syscall's successor; redirecting to the cancel
label lands at the tail branch. The decoder's whitelist leaves all
callee-saved registers, SP and its alignment unchanged at either transfer.
On AArch64 it leaves NZCV unchanged up to SVC. On x86-64 TEST changes
arithmetic flags, not DF, and the kernel-entry instruction may clobber
RCX/R11. The gate itself makes no memory writes. Reads are the pending word,
x86-64's two incoming stack arguments, and its return slot when returning.
The caller and Linux provide access to those locations (and the syscall's
own buffers). The check does not prove signal delivery, the signal handler's
compiled frame access, restart semantics, the separate cancellation restorer,
or effects of `__velc_cancel`. It does not establish S3 of `docs/assumptions.md`.

Wrong versions reverse the pending branch, pass the wrong syscall argument,
or move the end label one instruction later (each SAT). A wrong relocation
and a changed branch byte sequence also fail the structural and hash gates.
Linked controls edit the actual DSO: changing either displacement or
removing a label is rejected; moving the end label onto the cancellation
branch retains the code hash but must give SAT in the window query.

## `rt_sigreturn` on x86-64 and AArch64

```sh
python3 verification/asm/sigreturn.py x86_64 target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/sigreturn.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

`__velc_sigreturn` is the restorer in `crates/velc-thread/src/signal.rs`.
The check finds its sized ELF symbol in the ordinary unstripped archive and
interpreter. AArch64 requires four-byte instruction alignment and section
alignment at least four. A DSO entry must lie in the file-backed part of an
executable `PT_LOAD` with the same file offset as the section. Layout controls
hold the bytes fixed but change instruction/section alignment, executable
permission, file-backed coverage or the segment offset. All must fail.
For relocatable objects the check examines REL/RELA for the function section;
for a DSO it checks all REL/RELA near the function and refuses packed RELR.
It checks the SHA-256 of the raw instruction bytes, not the formatting or
linked addresses in objdump. The bytes are then decoded and checked. Do not
update the digest to accept a changed routine without checking the new
instructions and their contract. This does not verify the linker, kernel
loader or archive member selection.

### Comparison with musl 1.2.6

Reference: `src/signal/{x86_64,aarch64}/restore.s`, respectively, in the
SHA-256-checked release used by `tools/reference.sh`.

| Target | musl instruction | velc instruction | Effect |
|---|---|---|---|
| x86-64 | `nop` before `__restore_rt` | none at the entry; section aligned to 16 | musl's byte is not executed from the entry |
| x86-64 | `mov $15,%rax` | `mov $15,%eax` | different encodings; both set all of RAX to 15 |
| x86-64 | `syscall` | `syscall` | enter Linux with the same call number and stack |
| x86-64 | end of symbol | `ud2` | velc traps if the kernel falls through to this address |
| AArch64 | `mov x8,#139` | `mov x8,#139` | identical MOVZ encoding and number |
| AArch64 | `svc #0` | `svc #0` | identical exception instruction |
| AArch64 | end of entry | `brk #1` | velc traps if the kernel falls through to this address |

On AArch64 musl's `__restore` and `__restore_rt` share the entry address.
This is not an unwind or debugger-recognition comparison.

### Contract and controls

Exactly three instructions per target, with no branch: MOV, syscall/exception,
and the fallthrough trap. For every incoming register, flag and SP value, the
prefix before the syscall writes only the syscall-number register, sets the
Linux `rt_sigreturn` number (and AArch64 exception immediate zero), leaves the
stack pointer exactly unchanged, and does not read or write user data memory.
It preserves every incoming stack alignment, not establishes a new one. Saved
registers and flags in the signal frame are *restored by Linux*, not by this
prefix. There is no cancellation test or window in this entry. A valid kernel
signal frame and correct Linux/hardware behavior are premises; IRQs, privilege
transitions, exception state, and the kernel read and restoration are outside
this check. In particular, x86 `syscall`'s effects on RCX/R11 are not preservation
claims about the state after the instruction.

The decoder/footprint is handwritten. Z3 checks the negation of the encoded
kernel-entry argument contract, expecting UNSAT, and must answer SAT when the
syscall number is changed on each CPU. A different encoding of the same
modeled effect must still get UNSAT. A same-size mutation of the artifact must
be refused by the hash check, not because of an ELF parser or decoder error.
