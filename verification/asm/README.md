# Machine-code checks

CI runs `check.sh` on the output of its existing builds: the split archives
and native interpreter DSOs on both targets, plus the hosted x86-64 DSO for
`strlen`. The script also runs the controls. It does not produce an object.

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

| CPU | Inline | Naked | Global | Standalone files |
|---|---:|---:|---:|---:|
| x86-64 | 285 | 0 | 207 | 3 |
| AArch64 | 70 | 1 | 159 | 2 |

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

## Cancellable syscall assembly gate

```sh
python3 verification/asm/cancel_gate.py x86_64 target/velc/libvelc.a --z3 "$VERUS_DIR/z3"
python3 verification/asm/cancel_gate.py aarch64 "$SDK/lib/libc.a" --z3 "$VERUS/z3"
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

Exactly 43 x86-64 or 48 AArch64 bytes in the archive. The decoder models the
pending-word branch and syscall argument moves for every pending value and
all seven 64-bit input words. The ELF check binds the two branch relocations
and the three labels to the instructions; it does not attempt to prove a
linker, or check the linked gate in the DSO. For any relative PC in the input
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
and a changed branch byte sequence also fail the structural and hash gates,
respectively.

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
