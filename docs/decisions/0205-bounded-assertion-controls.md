# 0205: Bind bounded controls to the property they are meant to test

**2027-01-01 · Adopted**

The old gate accepted any failed assertion from the harness or syscall
model. A control claiming to test a syscall number could pass on an
unrelated errno assertion, including beside a memory failure. Bind each
control on both CPUs to its harness file and exact failed property, not
just its harness and result. The gate self-test refuses that combination.
The [native rollout](0202-bounded-x86-64.md) proved the reachability of an
assertion failure but did not enforce the association in the gate.

The mutex-attribute model now observes the native number, register words,
cache miss/hit counts, and both cache words before and after a call. For
`get_robust_list`, record the two local addresses in the checking build
before the instruction: both slots initially hold the same bits, so
inspection of their contents alone cannot distinguish them. The futex
model observes its initialized lock word while the local is live. The
number, register order, and operation are the statements of musl 1.2.6;
only the kernel's reply and writes are modeled. Swapping the two output
slots, changing the futex operation, and skipping the probe are controls.
No new executing trust or C caller obligation is added. The first probe
trial stopped at Rust's mutable-static reference diagnostic (53207626481);
copy the recorded option into a local before testing it. It was not a
control refusal.

Audit the complete rows as wrapper results, not premises. Standalone call
rows check native numbers, argument words, call count, cancellation route
and replies. The mmap remapped error now also checks its request. The
statfs model admits a whole independently written kernel image after
checking the cleared buffer, and checks preservation at an arbitrary word.
No claim is made about values the kernel supplies or writes through opaque
operands. VM waits are modeled at their erased boundary; the close model
checks descriptor forwarding to the AIO hook, but not its effects. The
search stubs do not model errno and do not give complete result credit.

Object checks start from symbolic live values. Use unrelated old values
in the stack getter failure frame, spawn scheduler output and spin-lock
neighbor. A control writes the old test constant on the getter's error
path. Rand's harness covers reseeded serial draws and the handoff to
threaded mode, not an unseeded draw or interleaved callers; the result is
limited, as is the first reseed it observes. The multibyte rows exclude the
internal-state (`ps == NULL`) paths. The remaining complete projections
check independent arguments and relevant initial values within the
explicit C storage and instruction premises, not memory safety of the
C caller, the hardware or scheduling.

The `srand48` check had the same frame problem: the saved and current
seeds were equal before a call that must copy one to the other. Start
from independent values and check that a control which skips the save
reaches that assertion. The other rand48 checks exercise draws through
the returned saved buffer and preserve the parameter words. Both native
subtraction models cover negative zero on exact cancellation. These
checks set the state first, so a wrong initial state of a process would
pass. Step 125 therefore listed `seed48` and the six draws as limited;
step 126 adds the first call of a process and a wrong initial increment,
and lists them as complete again.
