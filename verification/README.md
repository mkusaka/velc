# Assurance and evidence

Before changing a proof or implementation, read [AGENTS.md](../AGENTS.md),
the [proof guide](../docs/proof-guide.md), [implementation policy](../docs/implementation-policy.md),
[test policy](../docs/test-policy.md) and [decision index](../docs/decisions/README.md).

[The machine-readable ledger](../evidence/proof-ledger.json) lists each
exported name, symbol surfaces, the properties checked in the executing
code, participating Verus declarations, the boundary and the next specific
proof to write. A **checked-logic** label is not an end-to-end C function
proof. Some names only participate in a small checked decision, and a
labelled symbol may be a weak alias. **Unverified** means no machine-checked
logic is claimed for that entry, even when a neighboring routine is verified.

## What is actually built

The [reviewed no_std modules](components.py) are separately compiled by Verus and rustc, with
the same optimization flags, language edition and proc-macro erasure. Each
must match byte for byte. Only Verus-emitted objects are packaged in the
archive. The build extracts each member again and compares the resulting
bytes. The hosted comparison DSO uses only the PIC core. The dynamic
interpreter links the same archive, its own independently verified loader
object, which contains its assembly entry. The link map must identify each member.
`crt1.o`, `rcrt1.o` and `Scrt1.o` are separately assembled program entries.
No host libc is linked into these candidate outputs.

The checks require the pinned verifier, complete verification runs,
nonzero verified units and required declarations. Verus counts verification
units, **not** verified API names. Whole-crate mode does not prove ordinary
Rust outside participating blocks. The proof ledger cites the participating
code explicitly. Build modes exercise the default dispatch, an AVX2 ceiling,
SSE2 only, and the default core with the direct allocator. A ceiling cannot force unsupported
instructions to run on a host. Within a single matrix run, a private stage
shares the non-ISA-specific verifier artifacts. The PIC core is reverified
for each target, and the direct allocator is verified separately. The
checkpoint compares shared object bytes across all target directories and
checks the per-target archive members. No previous build is used as a
substitute for current proofs.

## What is proved, and conditional on what

* Transfer algorithms model byte values, initialization and pointer
  metadata. On a valid C-to-image association, the window, direction,
  snapshot and frame lemmas cover overlapping moves, disjoint copies, fills
  and exact unsigned comparison. Verified ABI adapters check control and
  result selection. The proof of an abstract write in the adapter is not a
  theorem that an arbitrary real C object was updated. The raw bridge,
  instruction semantics, all C validity and aliasing obligations, and the
  platform capability check remain trusted.
* String proofs cover length, scans, bitmap membership, ordered comparison,
  version numbers, bounded copying, padding, concatenation, pointer selection,
  token delimiters and continuation slots. For the iterative constant-space
  [Two-Way matcher](../crates/velc-string/src/verified_find.rs), candidate
  suffix elimination is checked in both alphabet orders, the selected
  period and the safety of each forward jump are proved, and the result is
  the earliest occurrence or no occurrence. Binary windows treat NUL as
  data. String views end at the first NUL. No asymptotic wall-clock or
  machine-level instruction count theorem is claimed.
* The [static parser](../crates/velc-intparse/README.md) proves key prefix,
  digit-span, range and result properties, and that every load is inside the
  string and every store has a right. That the C caller gives a string and an
  end slot is a named promise; stores to errno and foreign layout are
  trusted. The alias ABI is checked separately.
* The [allocator](../crates/velc-alloc/README.md) checks class routing, slot
  issuance and release, disjoint alignment, envelope arithmetic and
  transactional resize under a tracked abstract live-block model. It
  assumes valid metadata, lock exclusivity and exact live pointers; no
  proof of complete raw heap ownership is claimed.
* [Runtime checks](../crates/velc-rt/src/README.md) include auxiliary-vector
  state, startup and TLS placement checks and error decoding. They do not
  prove kernel behavior, FS register setup, assembly or asynchronous effects.
  [Stream checks](../crates/velc-stdio/README.md) include output arithmetic,
  digits, mode and line bounds, flag and length scanning, GP cursors,
  retry progress, EOF/error and allocation/publication plans. This is
  not a complete format grammar, FILE lifetime or variadic ABI theorem.
* The Linux-specific checks cover selected memory, path, descriptor,
  signal flag and kernel result decisions. Static C differential tests
  additionally exercise actual mappings, signal handlers and termination.
  Directory state checks include initialization, entry advancement, close,
  failed seek and rewind. Signal mask predicates account for reserved IDs;
  timing checks cover fractional alarm/time conversions, not their delivery.
  They do not prove syscall behavior or concurrent process properties.
* The initial-thread environment logic verifies the first matching index,
  stable compaction over duplicates, slot replacement and terminated append.
  The model relies on readable C storage, live borrowed entries and the
  kernel/allocation boundary. Injected allocation failures and guard-adjacent
  entries are separate native tests. No concurrent mutation is supported.
* The parsers of DNS messages (`wire_names` and `wire_records` in `net`, the
  answers in `resolver`) are proved for every sequence of bytes and every
  position: no access outside the message, writes to a name only below the
  smaller of the caller's space and 254 bytes, and an end of every loop. The
  steps through references are counted as in musl. Positions, lengths and the
  accepted messages equal a model of musl's source, which was written by hand
  and is compared with musl by `tests/aarch64/dns`; the text of a name is not
  part of the model. `dn_comp`, `ns_parserr` and the accessors of 16 and 32 bits
  are proved from the C entry on: every store is in the output or the table, and
  the data of a record lies in the message. Trusted are the C caller's pointers,
  as each function states, and in `net` the plain Rust that stores results in an
  `ns_msg` or `ns_rr`, field by field.
* The lookups of `netdb` are proved for every `/etc/services`, every answer of the
  resolver unit and every size and alignment of the caller's buffer: the arrays of
  pointers, the addresses and the names lie in the buffer, do not overlap and are
  aligned, ERANGE comes where the space is missing, and `getaddrinfo` fills each
  node of its block. Not proved is `freeaddrinfo`, which walks the caller's chain.
* `catopen`, `catgets` and the `gettext` family are proved for every file, every
  `NLSPATH` and every plural rule: no access leaves the path buffer or the file, a
  message is a string that ends in the file, and a rule is evaluated with bounded
  depth and work. The list of bindings is safe Rust behind the lock; that only the
  holder of the lock reaches it is trusted.
* The search of `execvp`, `ttyname_r`, `confstr`, `wmemset` and the walk of `sendmsg`
  over control messages are proved for every input and size: each store is in the
  buffer, and each path that goes to the kernel ends in it. The [machine-code
  check](asm/README.md#variadic-execl-execle-and-execlp-entry-adapters) checks
  the assembly handoff to the `execl` family helper on both CPUs; it does not
  check the raw sentinel scan that supplies the arguments to the verified copy.
* `strftime` and `wcsftime` are proved from the C entry on, for every format, every
  value in `struct tm` and every text of a locale: no element outside the size
  given is written, there is a zero in it unless the size is zero or `wcsftime`
  meets an invalid text, and a result that is not zero is the length of the
  string. It also ends for every locale: only `%c`, `%x`, `%X` and `%r` lead to a
  format of the locale, so a fifth one inside another belongs to a circle and
  fails as an unknown conversion does. musl calls itself there until the stack is
  used up. That the digits and names are the right ones is not proved but tested.
* The rest of `resolver` is proved for every file, every datagram and every result
  of a system call: the exchange over UDP and TCP, `/etc/resolv.conf`,
  `/etc/hosts`, the lists of addresses and their order. No access leaves a buffer,
  an accepted length fits the buffer or was announced by a TCP answer, and socket
  addresses have exactly the bytes of their server. That the loops over files and
  datagrams end is not claimed. Trusted are the functions of `kernel.rs` and seven
  calls of C. The block in which `gethostbyname`, `gethostbyname2` and `gethostbyaddr`
  keep their result is freed once, with the right to it; that the program does not use
  the last result any more is its promise.
* Path leaf checks cover basename/dirname scans and bounded duplication
  decisions, subject to the C storage and allocation contracts. A guard-page
  test separately checks bounded strndup on input without a terminator.

## Concurrent code

The older proofs check single decisions. For the units below the atomic
operations of the shipped functions are verified themselves: the permission
for the shared word is inside a vstd invariant, so no interleaving can reach a
state for which the invariant does not hold.

| unit | proved for every interleaving | not proved |
|---|---|---|
| `sem` | every change of the semaphore is a step of the model below, and the futex calls are part of that; tokens are neither made nor lost; a wait that returns 0 took one and a post that returns 0 added one; a sleeping thread beside a token always has a wakeup or a woken thread on its way; the count of waiters is exact modulo 2^32, whatever ends a wait; `sem_getvalue` stores a value that the semaphore had | that the calls end; `errno` |
| `velc-lock`, the lock inside 14 units | every change of the lock is a step of the model below, and the futex calls are part of that; at most one owner; a sleeping thread always has an owner or a wakeup that acts for it; a thread that owes a wakeup makes it, with the operation that reaches the sleeping threads; who releases the lock has the key that it got with it | the contents of protected memory; unconditional termination |
| `stdio`, the lock of a `FILE` | exclusive ownership and wake obligations; a fresh acquisition takes the slot from the exact release that published it, or from initialization; an automatic last release deposits that slot | typed access to stream contents, recursive depth, and the same-slot premise across separate C calls and after fork (C3, C5) |
| `wait`, normal mutexes | the same, with the two words of a mutex; a thread that slept is counted and woken once; 0 from a lock call means that the thread owns the mutex or that only the depth changed, an error that it did not get it | robust and priority-inheriting mutexes; the depth of a recursive one |
| `wait`, private conditions | with the ownership of every node and any number of waiters: the list keeps both ends, both links and the order; only the owner of the gate touches it; a waiter returns only with all of its memory, and a signal only when no leaving waiter needs its count; a thread that was signaled does not touch the condition again; a signal opens the door of each waiter that it took and wakes it; a waiter sleeps only while somebody still has to open its door or a wakeup is on its way | conditions that processes share, apart from their decisions; the C entries around `notify` and `wait_in_list`; the mutex inside a wait; masking of cancellation |
| `thread_sync_extra`, barriers | the gate and round counts have a safety proof. On the registered, multi-party path, a filled round publishes its phase and wakes everyone still sleeping on that futex under P9 alone. Count one returns the serial result without registration, publication or wake. Drainage after publication needs only P10, weak fairness of actual departures. Under P11 the sole destroyer reaches a successful zero observation and the private path has no further wait | shared-entry futex progress and individual waiter return; an observation ordered after the final drain; passing the shared destroyer's VM wait |
| `thread_sync_extra`, `pthread_once` | every change of the control is a step of the model; one thread at a time runs the function; a call that returns has evidence that somebody has done it, and `done_for_ever` shows that nobody begins it again; in the fair model retry follows cancellation, and after the last cancellation the control reaches done and its kernel wait queue empties | that the caller's function ends without the fairness premise; that individual C calls return |
| `thread_sync_extra`, spin locks | at most one owner | that a thread which spins gets the lock at some time |
| `sync`, reader-writer locks | every change is a step of the model, and the futex calls are part of that; a writer is alone; 0 from a lock call means that the thread has its part, an error that it has not; who removes the mark wakes everybody, with the operation that reaches them; under continuous demand and P7, some reader or writer gets in | individual admission: a writer may wait forever while overlapping readers keep the lock nonempty, as with musl 1.2.6 |
| `velc-lock`, VM gate | the history records pin counts, futex sleeps and wakes, wake obligations, and successful observations; after new pins stop under P8, a demand episode reaches a successful observation, which can be of an earlier zero | per-caller termination under contention or completion of the subsequent mapping syscall; overlapping pins can delay the wait forever, as with musl 1.2.6 |
| `velc-alloc`, class cell | the owning slot checks out the typed class cell right, returns the final value before unlock, and passes the slot through the release and next acquire | the live invariant's binding to the initially full slot (C1), the raw cell bridge (A3), and the fork close/reopen boundary (C9); `Drawer` and `Berth` have separate publication assumptions |

| Progress theorem | Premises and scope |
|---|---|
| Named blocking admission for the signed `velc-lock` | A fresh ticket is admitted only by its call's successful exchange. After the last bypass, weak fairness of release, wake, woken retry and the named exchange while free without sleepers gives admission. This does not prove starvation freedom or an individual C return. |
| Named blocking admission for a nonrecursive FILE acquisition | The marked unsigned lock uses the same ticket theorem and fairness on its own checked exchanges. This says nothing about recursive saturation, owner death, fork reset or return of a higher-level stdio operation. Neither row applies to mutexes. |

`verification/liveness.py` checks progress theorems in the models
`sem`, `lock`, `lock_calls`, `crowd`, `mutex`, `door`, `once`, `rwlock`, `vm` and `barrier_round`, with the
[verus-tla](https://github.com/anvil-verifier/verus-tla) library at a pinned
commit. A model there has no transition relation of its own: it uses the steps
file of the unit. The invariant of the shipped code holds a history that only
such a step can extend, and the model shows that these histories are the
beginnings of its runs. The progress itself is a theorem about the model. The
library is a tool of the proof and is not part of any shipped object.

[The list of assumptions](../docs/assumptions.md) says what is taken for granted
about futexes, scheduling, signals and memory, where, and which test covers it.
In short, assumed are: the caller gives a live, initialised object; the futex call
compares and sleeps in one step and wakes the threads it says; vstd's model of
atomics; that only an owner unlocks; and, for the liveness proofs only, that a
thread which can run runs at some time. An operation keeps the memory order of
the source, and a load or a failed exchange is given no meaning. The one read
whose meaning is argued by hand, the count of a mutex, is explained in
`crates/velc-wait/src/mutex_steps.rs`.

`verification/orders.py` tests that argument, and that an owner sees what the
last one wrote. The gate of a private condition passes its list on at the exact
release that the next owner reads, and the door of a waiter its node at the store
that opens it; the count of a signal and the word that decides who a waiter
belongs to take their orders as enough (M3 in the list). Two signed locks check the handoff through a pocket of their own:
the class lock of the allocator and the gettext lock. The word of the lock passes
on the permit that says the pocket is filled; the ticket for the contents (the
cell of the class, the default domain) is taken out after the lock is owned. The
raw bytes that the ticket speaks of are outside the result. The FILE owner
word also checks a slot handoff, without a right to the FILE contents. The
other lock proofs do not make this handoff claim. The search runs the shipped
functions with
[loom](https://github.com/tokio-rs/loom), which tries every order of the steps
and every value that the C11 memory model lets a load return: completely for
most tests with two threads, and with a bound on the preemptions otherwise. The
barrier trials in loom are bounded and are separate from the Verus proofs of
round safety and phase progress. The search finds no failure of a mutex with weaker orders than
those shipped either, so it does not show that they are needed.

`verification/static.py` lists the
trusted functions, and refuses ghost state that is made from nothing anywhere
else.

## Memory

In most units the raw memory accesses are trusted. The arrays of `regex` own
vstd permissions for their blocks, so their unsafe operations are verified for
any length, with `realloc` and `free` as the trusted boundary
([details](../crates/velc-regex/README.md#what-is-proved)).

The buffer of a `FILE` owns the permissions for its bytes in the same way, and
so do the memory of `fmemopen`, `open_memstream` and `open_wmemstream`. For every
order of calls, no access leaves the buffer, no byte without a value is read,
both windows are never in use together, and the bytes come out in the order in
which they went in ([details](../crates/velc-stdio/README.md#what-is-proved)).

The allocator owns the permissions for every byte that the kernel gave it. A
block takes its part of them along to the C caller, who brings them back with
`free` or `realloc`. So a block lies in its mapping, is aligned and long enough
and shares no byte with another one, for every order of calls. The lock of a
class passes the right to its state through a checked slot handoff; the raw
bridge from the cell right to a reference remains trusted
([details](../crates/velc-alloc/README.md#memory)).

## Calls between units

Each unit is an object of its own, so neither rustc nor Verus sees that a declaration
in one unit fits the definition in another. `crates/velc-base/src/contracts.rs` has one
entry for a function, with its type, whether it is safe, and its contract:

| in the unit | what it does |
|---|---|
| `linked! { free }` | declares the C symbol and gives Verus the contract as an assumption |
| `defined! { free }` | rustc compares type, ABI and safety with the definition, Verus proves the contract for it; no code comes from this |

An entry with `requires` is unsafe on both sides. `Tracked` arguments carry the right to
a block or a word along. They have no size, so the machine code and the C ABI stay as
they were, and a C caller owes what the entry asks for as his promise.
`verification/contracts.py` finds what the compilers cannot see: another declaration of
a function that has an entry, an entry that no unit or the wrong one is compared with, a
safe function that reaches unproven code, and a name with two definitions in the
archive. `--wrong` shows on eleven wrong versions that this is refused. What still
rests on nothing but reading is in `docs/porting/contracts-pending.tsv`, which may only
get shorter, and what is taken for granted in U1 to U4 of
[the assumptions](../docs/assumptions.md#calls-between-units).

To move a function: write the entry, add `defined!` beside the definition, replace the
declarations with `linked!`, remove the lines from the pending table and run
`contracts.py`. `errno.rs` and `heap.rs` are the safe interface for `errno` and for a
single object from `malloc`; `files.rs` declares the hidden bridge to `velc-base`'s `plain::open_path`.

## State that threads share

A `static mut` says nothing about who may use it. Two types in `crates/velc-lock/src` tie
the memory to a right that safe code cannot make or copy, so its use is safe code:

- `Locked<T>` (`locked.rs`) is a lock with the state behind it. `enter` gives a `Held`,
  the only way to the state, and `leave` takes it back. In verified code `leave` asks for
  the condition (`Rule::good`) which the next owner gets from `enter`. The random family
  can borrow the same state without a key through `enter_leaf` while alone (M10, B13).
  The caller must exclude reentry and first peers for that loan; `leave` still requires `good`.
- `textdomain` checks out its default-domain ticket from the shared gettext gate.
  It puts the ticket back before every guard release; the ELF import, the raw
  string and allocation operations, and unguarded use of the returned pointer
  stay outside that proof.
- `Settled<T>` (`alone.rs`) is written with the right of the only thread, `Alone`, and
  read by everybody afterwards. `Alone` is claimed where the process starts.

Both rights have no size, and rustc checks their use also outside `verus!`. M9 and M10 of
[the assumptions](../docs/assumptions.md#memory) are what stays trusted. State that the
program can change by its C name (`__environ`), and state behind a protocol of
atomics, do not fit.

## Bounded checks

`verification/bounded.py` runs [Kani](https://github.com/model-checking/kani)
on shipped code with or without Verus proofs. Filling gaps in Verus coverage
is one use; the AVL, condition-queue and allocator harnesses also overlap it.
A harness checks every input within its stated size and step limits. Its result
does not extend beyond those limits. The harnesses in `verification/bounded` are
compiled with `cfg(kani)` alone. The runner requires native Linux and
`--arch aarch64` or `--arch x86_64`. The proof map reads the same target lists
from `bounded.py`, and only the harness on that target supplies result credit.
A passing harness does not prove the model of an instruction or the kernel.

The unit table below states the original AArch64 scopes. The target split is:

- Shared Rust: `aio`, `alloc`, `avl`, `buffer`, `execpath`, `filexfer`,
  `identity`, `mb`, `memadvice`, `net_unit`, `posixmq`, `postimer`, `process`,
  `procfd`, `scan`, `search`, `spawn`, `strtod`, `sysadmin`, `thread_meta`,
  `thread_sync_extra`, `vector`, `wait`, `wctype`, `xattr`, the pthread and
  complex checks in `velc-c`, and its `stdlib::seeds` and `stdlib::numbers`.
  Also shared are `ipc::semaphores`, Linux `unmap`, `mappings`, `owner` and
  `duplicate_closed_on_exec`, POSIX `waiting`, `rename_with_flags` and
  `adjusted_clock`, and runtime `closing` and `write_at`. The syscall rows
  need native numbers and a stub at the instruction or cancellation gate.
- Native ABI or legacy syscall paths: `dirfd`, `event`, `fsmeta`, `fsstat`,
  `inotify`, `termios`, `tmpfile`, `ipc::all`, the `velc-c` signal-call rows,
  Linux `all`, `protect`, `polling` and `control`, POSIX `all` and
  `file_times`, and runtime `all` and `second_descriptor`. A pointer passed
  through the stub does not prove a C layout. In particular the filesystem-stat harness is not a `stat`
  harness, and the signal rows do not exercise `sigaction` or a restorer.
- Architecture-specific paths: `quad` checks binary128 `long double`, not
  x86-64 binary80, and stays AArch64-only. `stdlib::numbers48` reuses the
  Rust statement with separate stubs at the `fsub` and `subsd` boundaries;
  both check the negative zero of exact cancellation in downward rounding.
  The seed and draw harnesses also make their first call without setup, using
  the initial seed and parameters from musl's `src/prng/__seed48.c`.
  Assembly entries are not attributed to Rust harnesses that bypass them.
- On both CPUs, `velc-c::signal_sets` checks the eight signal-set entries,
  including overlapping storage and unused tails. The terminal checks
  observe command-specific pointer operands and the drain cancellation
  route. The PID queries model only zero-or-error ioctl replies.

The shared support files are `calls.rs` and the per-architecture number tables.
For x86-64 the reference is musl 1.2.6 `arch/x86_64/bits/syscall.h.in`,
`arch/x86_64/syscall_arch.h`, and the relevant C wrappers. A native number is
not copied from a velc syscall wrapper. `bounded.py` lists what has qualified;
classification alone does not enable a harness. The x86-64 event and
inotify fallback checks use the int-or-error kernel model and compare the
whole call transcript, including register operands and cancellation. The
x86-64 `utimensat` check also observes the two legacy timevals at the call;
`tcgetattr` admits only zero or an error from Linux. None of these models
checks how a kernel makes those choices or interacts with other threads.

At the rollout base the proof map gave x86-64 217 complete and 48 limited
result verdicts. Step 125 gives some of those results higher-priority Verus
verdicts; the review also limits `rand` and `srand` to the exercised
reseeded serial sequence. For the probes of robust and PI mutex attributes,
Kani checks native registers, cache behavior, and the wrapper result over
zero-or-error kernel replies in one thread. The multibyte harnesses do
not use `mbrtowc`, `mbrtoc16` or `c16rtomb` with an internal state (`ps == NULL`).

Of the original complete AArch64 names, nine are limited on x86-64: `epoll_create`,
`epoll_create1`, `epoll_pwait`, `epoll_wait`, `eventfd`, `signalfd`,
`inotify_init`, `inotify_init1`, and `tcgetattr`. The six event names and two
inotify names have the finite transcript and int-or-error reply bound;
`tcgetattr` uses the zero-or-error check. `creall`, `cimagl`, `conjl`, and
`cprojl` get no x86-64 Kani credit from the binary128 harness.

| unit | for all | compared with |
|---|---|---|
| `quad`, `long double` on AArch64 | operands of comparisons, negation and conversions from and to `double`, `float` and integers; sums and differences with an operand that is not finite | the IEEE 754 arithmetic of CBMC, rounding to nearest, without exception flags |
| `quad`: `floorl`, `ceill`, `truncl`, `roundl`, `modfl`, `rintl`, `nearbyintl`, `lrintl`, `lroundl`, `logbl`, `frexpl`, `ilogbl`, `nextafterl`, `nexttoward`, `nexttowardf`, `fmaxl`, `fminl`, `copysignl`, `fabsl`, classification and sign | arguments, in every rounding mode | the encoding of the exact result, and the exception flags |
| `velc-c`, `quad`: parts, conjugate and projection | arguments | encodings |
| `dirfd`, `event`, `execpath`, `filexfer`, `fsmeta`, `identity`, `inotify`, `ipc`, `linux`, `memadvice`, `net`, `posix`, `posixmq`, `postimer`, `process`, `procfd`, `rt`, `velc-c` (signal masks), `sysadmin`, `termios`, `thread_meta`, `vector`, `xattr`: 187 functions that are one system call, `poll`, `statfs` and `fstatfs` (`fcntl` without `F_GETOWN` and `F_DUPFD_CLOEXEC`, which are in the next row) | arguments and answers of the kernel | the statement of musl 1.2.6: the AArch64 number, every register, cancellation, the result and `errno` |
| `dirfd` `third_descriptor`, `ipc` `semaphores`, `linux` `duplicate_closed_on_exec` and `owner`, `net` `new_socket` and `accept_with_flags`, `posix` `waiting` and `file_times`, `procfd` `priority_from_kernel`, `rt` `closing`, `second_descriptor` and `write_at`, `tmpfile` `file_or_directory`, `vector` `write_at` and `with_flags`: 16 functions with several calls | arguments and answers of the kernel; at most four calls, so a wait for a busy descriptor ends after four | the algorithm of musl 1.2.6, replayed with the same answers, makes the same calls in the same order and gives the same result and `errno` |
| `velc-c` (pthread attributes), `spawn`, `termios`: the functions that only read or change an object | contents of the object and arguments | the statements of musl 1.2.6, and that no other word changes |
| `wctype`, the functions with a locale | characters | the functions without one, which `tests/aarch64/every` compares with musl |
| `sysadmin`: `issetugid`; `aio`: `aio_error`, `aio_return`; `thread_meta`: priority ceilings and concurrency | the auxiliary vector, contents of the object, arguments | the statements of musl 1.2.6 |
| `thread_sync_extra`: spin locks | one call in one thread, from a free or a taken lock; not what other threads do | the statements of musl 1.2.6 |
| `regex`, the array of the engine, with the slices that its Verus proof leaves out | one operation from any valid state of up to 9 elements, with an allocator that may fail | a plain array, and the count of live blocks |
| `mb`, one character of `mbrtowc`, `mbrtoc16` and `c16rtomb` | explicit state only: the listed starting states and a single character, in both locales | the algorithms of musl 1.2.6, with the state and `errno` |
| `mb`, one character of `wcrtomb` | a destination that is not null and any character, in both locales; `ps` is always null, and the implementation ignores it | the algorithm of musl 1.2.6, with `errno` |
| `avl`, the rotation of `tsearch` and `tdelete` | subtrees of any height up to 90, so not bounded by the size of the tree; Verus proves it with the memory of the nodes | the order of the keys, balance, heights and the reported change |
| `avl`, insertion and deletion | any key in any tree of up to two levels, with an allocator that may fail; Verus proves all trees | a set of keys and the same rules for the tree |
| `wait`, the queue of a condition | six sequential arrivals or departures on three waiter nodes; Verus checks the list for any number of waiters | a list of numbers |
| `velc-c::stdlib` | all scalar inputs of `rand_r` and the `rand48` family, from the initial state of a process and from any state that an earlier call set; one `srand` from the initial state and serial draws after it, with at most one handoff to threaded mode; Verus proves the multiplications, which give arbitrary results here | the operands, the new state, the result and the saved seed are those of musl 1.2.6 |
| `search` | 4 calls of `insque` and `remque` on 3 items; tables of up to 4 elements for `lsearch`; two keys of up to one byte, and seven fixed keys that make the hash table grow, with an allocator that may fail | lists, and the data stored with each key |
| `alloc`, a class of the small pools | sequences of 4 calls of allocate and free on a slab of 2 slots, with a kernel that may have no memory, with and without the return of an idle slab | the contents that the caller wrote, the header, and the distance of live blocks |

With `--long` also `scalbnl` is checked for all numbers, and sums and
differences of finite operands, in three ranges of the difference of their
exponents; each takes up to an hour. What `lrintl` returns for NaN is left
open, as in C. Products and quotients are too hard for the solver. Their
rounding and their integer steps are proved with Verus in
`crates/velc-quad/src/exact.rs`,
and `tests/aarch64/quad` compares samples.

## Wrong versions made by rule

`mutants.py` has chosen wrong versions, each of which the verifier must refuse.
`mutation.py` makes them by rule, for code and for contracts, and asks who notices:
the proof, a test of the unit against musl (`mutation-tests.tsv`), or nobody. Its head
explains the classes. It proves nothing and is not counted as a proof. A push tries
the functions that it changed for four minutes and reports; survivors do not fail the
job. `.github/workflows/mutation.yml` takes a quarter of all mutants each week. Its
artifact `mutation-table` holds the raw results; several of them in one directory make
the table:

```sh
python3 verification/mutation.py report --work RESULTS --write    # docs/porting/checks/mutation.tsv
python3 verification/mutation.py report --work RESULTS --list survived,undecided
```

A survivor in code asks for a stronger `ensures`, a test case, or, if nobody can see
the difference, a row with the reason in `mutation-equal.tsv`. A survivor in a contract
is a clause that no proof of its unit needs. For a proven body that is harmless. For a
trusted body it is a claim, or a promise of the caller, that only a property test can
check. One that was judged has a row in the same file, which says what the clause is for.
Units that include a shared file are not asked about its contracts, private
predicates (`spec fn`) and loop invariants are not changed, and one change is made at a time.

## Review discipline

The review gate pins **whole input files**, including all trusted
implementations and their contracts, raw assembly, target/configuration
scripts, memory and syscall profiles, toolchain pins, proof scripts and ABI
inventory. It also checks the approved linker-only attributes and opaque
type marker. A changed unreviewed body under an unchanged function name
must fail. The fingerprints are a review tripwire, not a signature or a
defense against an authorized committer who changes both the code and the
pins. Inspect both diffs before accepting a new snapshot.

After intentionally editing a pinned file, generate a candidate manifest
with `python3 verification/boundary.py --preview > review-candidate.json`,
compare with `verification/reviewed.json`, and inspect the actual source and
profile changes; `--changes` lists what is newly trusted, which is what to
read first. Replace the reviewed file only after that review. The
normal build never updates it automatically. Run `make check` and, in a
Git checkout, `make evidence` before sharing a new milestone.

`verification/negative.sh` checks isolated changes to a trusted precondition,
a verifier-skip marker, CPU profile and raw move instruction. The ledger
also tests a missing anchor against an otherwise complete report. The
actual verifier mutations target substring matching, copy return, early
reallocation retirement, privilege handling, GP advancement, reserved
signals, static PIE relocation, dynamic relocation and jump return normalization. Each must fail before object emission.
These tests do not imply that every possible misuse of a verifier is caught.

The trusted computing base includes the verifier and its libraries, Kani with CBMC
and its solvers (CaDiCaL, Kissat) for the bounded checks, Rust/LLVM,
assembler and linker, CPU, machine ABI and kernel; foreign memory must remain
valid, stable and appropriately non-overlapping. No concurrent conflicting
access, MMIO, invalid pointers or misuse of the allocation family is in scope.
Guard pages, exact results, library ownership, ELF link maps and benchmark
controls remain empirical checks independent from deductive verification.

### Byte classification, ordering and directory records

`make leaves` checks C-locale ctype for EOF and all unsigned byte values;
the numeric predicates themselves participate in verification. The public
weak locale variants share their checked implementation address with a strong
entry point. Heap and insertion sort, reverse/monotone input paths, the
bijection of input records, sorted rank sequence and binary-search
completeness under consistent comparator signs are checked; the harness
checks permutations and ordering independently (no assumed order for ties).
These proofs hold the rights to every byte of the array, so the records and
their ranks are what is in memory. The bounds and the bijection hold for every
comparator, the order for a consistent one. Callbacks, callers' comparator
consistency and the exchange of up to 32 bytes at two proven places are
external. The directory parser separately checks record sizes, terminated
names and cursor bounds before exposing a directory entry. The adapter
forming a slice over kernel writes and directory object ownership remain
outside this proof. A test-only parser adapter checks both sides of a guarded
buffer and malformed lengths without exporting it in a production object.

### Additional linked boundaries

- Static PIE: the plan checks ELF segment geometry, dynamic table restrictions,
  RELA target windows, modular bias calculation and RELRO protection bounds.
  The kernel mapping, bootstrap assembly, foreign reads and writes and actual
  page permissions are not axioms of a whole-image proof. Independent probes
  inspect the live mappings of a controlled process and reject altered
  metadata. See the [profile](../crates/velc-boot/README.md).
- Nonlocal jump: checked normalization and signal-mask selection do not prove
  preservation of saved registers by assembly. Both guarded buffer edges,
  actual handlers and saved signal masks are exercised with a C fixture.
- IEEE binary32/64: bit decisions and rounding-control plans are checked
  separately from transport through floating registers and CPU status flags.
  Next-value lattice steps, significand normalization and decomposition
  plans participate in the checked code. Pointer writes remain trusted.
  Test evidence is for masked traps and ordinary denormal handling. It does
  not extend to general long double, DAZ/FTZ or all floating environments.
- Time: Gregorian normalization and signed calendar arithmetic are checked;
  bounded [TZif and POSIX rules](../crates/velc-timezone/README.md) add
  file layout, strict transition order, lookup progress and mktime offset
  selection. Seven pinned regions and the read-only local setting exercise
  the actual I/O path. File contents, the kernel and publication are trusted;
  leap tables are not supported.
- [Narrow string scanning](../crates/velc-scan/README.md) proves digit
  span and overflow arithmetic, not complete grammar, ABI or write effects.
  The allocator checks nominal-size header offsets, conditional on valid
  caller ownership and an honest raw metadata read.
- Socket message checks cover ancillary advancement, batch bounds and error
  classification. Ancillary storage, descriptor ownership and syscall
  behavior are tested with local socket pairs, not machine-verified.
- Temporary-file creation uses the kernel entropy source, exclusive named
  creation and a bounded collision loop. The one explicit
  `exec_allows_no_decreases_clause` marker is restricted to
  `velc-temp/src/entropy.rs::gather`: the kernel may interrupt indefinitely.
  Verified byte-window and success-count contracts remain mandatory. Of the
  template only the six marks before the suffix change, and they come back if
  the call fails. Entropy quality, kernel guarantees and eventual progress are
  not machine-verified. No predictable seed is used on denial.

### Dynamic application assurance

The [dynamic linker](../crates/velc-ldso/README.md) is not part of the
shared library that the benchmark harness uses. Its README says what is proved
about headers, tables, relocations and the check of a mapped file on x86-64.
`_dlstart` is assembly: its ledger entries refer to the checked code that it
calls. The kernel, the list of objects, called constructors and the promises of
the C caller stay trust boundaries. The tests switch an isolated interpreter
path between the oracle and velc; they do not change the system interpreter.


### Additional bounded domains

- C and C.UTF-8 conversions verify encoding equations, character-state
  transitions, width and category decisions. The 9,892,625-case oracle
  comparison also exercises unsupported and split sequences. C pointers,
  raw output, static state and process locale publication remain trusted.
  Wide search proofs cover modeled first/last and substring selection;
  physical pointer results and the write frame are separate obligations.
- The binary64 formatting path has a verified argument cursor and selected
  rounding/limb arithmetic. Snapshot, restore and effect of x87/MXCSR
  hardware are not proved. The floating environment test covers 393,216
  observations on masked exceptions, not exotic trap modes.
- Signal waits and fork, exec and wait use real syscalls. The proof scope
  is error, numeric argument and result decisions. The process fixture
  forks and executes itself only. It does not verify multithreaded fork,
  cancellation, general callback behavior or a kernel process model.


### Scoped component and thread-attribute assurance

The runtime-built shared object and the hosted leaf DSO have different
roles. The former's dynamic API has separate checked routes for one-shot
errors, request status, address windows, bounded symbol names, explicit
plugin paths, descriptor capacity and sticky promotion. Verified file
geometry and the replacement loop prove no page replacement request is
outside the designated reservation. `mapping::replace` and `zero_tail`
are explicit physical effects. No proof of the actual VM, descriptor
identity, lifetime of mappings, C callback behavior, concurrency or complete
linker semantics follows. A second dlerror() mutant is required to fail.

The PATH-search test self-execs only its own binary. Header and runtime tests
cover LP64 thread, mutex, condition and barrier attribute storage (not the
creation of threads), including custom and capped main GNU_STACK sizes.
Built-in locale tests cover selection independently of the global setting.
See the per-symbol ledger before relying on any property.

Native entry ownership is measured separately from the proof witness. Each proof-ledger row includes all ELF archive members defining that public name, the interpreter input actually selected by the linker, and the crates of the checked logic cited by the row. An independent read of the final interpreter dynamic symbols must agree with the link-map entry's address, its containing input section and the original type, size, binding and visibility. Entry assembly can have no checked-object owner. This distinction is intentional: a verified object may contain raw instructions or unverified code, and neither co-residence nor an equal address proves any transitive call or complete C contract. Hosted fnmatch's trampoline is not evidence for the native locale matcher.
