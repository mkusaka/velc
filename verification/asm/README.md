# Machine-code checks

## `rt_sigreturn` on x86-64 and AArch64

```sh
python3 verification/asm/sigreturn.py x86_64 target/velc/libvelc.a target/velc/libc.so --z3 "$VERUS_DIR/z3"
python3 verification/asm/sigreturn.py aarch64 "$SDK/lib/libc.a" "$SDK/lib/libc.so" --z3 "$VERUS/z3"
```

`__velc_sigreturn` is the restorer in `crates/velc-thread/src/signal.rs`.
The check finds its sized ELF symbol in the archive and the interpreter, rejects
relocations near the bytes, and checks the SHA-256 of the raw instruction bytes
(not the formatting or linked addresses in an objdump listing). The bytes are
then decoded and checked. Do not update the digest to accept a changed routine
without checking the new instructions and their contract.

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
