# A prototype of velc as crates that import each other

`proto/` has the units cancel, tsd, wait, thread_sync_extra and thread as ten Rust crates.
They import each other as crates, and one thin crate on top has the names that C sees. The code,
the contracts and the proofs are those of the shipped units; they were only moved. The shipped
build does not use `proto/`. This page says what was measured, what failed, and which rules follow
for the whole library.

The pinned Verus is c2ee7483 and rustc is 1.100.1, with `RUSTC_BOOTSTRAP=0` and no `-Z` flag.
Nothing here needs a nightly feature.

## The five questions

| question | answer | evidence | limits |
|---|---|---|---|
| 1. Do proofs cross a crate border? | Yes: contracts, tracked types, type invariants, broadcast lemmas, opaque and external_body functions, generics. All crates are proved on both machines and every object is the same from both compilers. **But Verus trusts every `.vir` that it gets**, so the build has to seal them. | run 52173830043: AArch64 10 crates, 401 verified, 0 errors; x86-64 9 crates, 399 verified, 0 errors; `proto/border/` | The seal becomes part of what we trust. `.rmeta` is never the same. |
| 2. What has to be proved again? | The changed crate and all crates above it, always. The digest of the `.vir` cannot decide it: a changed macro is not in it (shown). | run 52172003502: all crates 12.3 s on AArch64, 18.5 s on x86-64, one after the other | An optional memory of solver answers saves about 10 %. |
| 3. Size and speed? | With a finer cut the empty program is as large as with the present velc; if all units are cut so, it is 4,124 bytes of text (musl 2,620). An entry costs one jump. | runs 52167441190, 52170854253 | The present cut makes it 11 to 17 KB larger. The finer cut of all units is only tested with the thread tests. |
| 4. Are functions replaced one by one, as with musl? | Yes, for all 66 public functions of the prototype. | run 52173907536: 17,160 real static links on each machine | 19 functions are used inside libc in another way than in musl, the same 19 as in the present velc. |
| 5. Do Rust names leak? | Not from libc.so. In libc.a they are global and hidden, and **a crate of the same name in a program does collide**, silently. `-Cmetadata=velc` for all crates prevents it. | runs 52167441190, 52170854253, 52173907536 | The hash of the name depends on the version of the compiler and on `-Cmetadata` only. |

## The crates

```text
velc_entry   C names only
   |
velc_cond    condition variables, C11 cnd
   |
velc_thread  create, exit, join, cancellation
   |
velc_mutex   velc_sync   velc_tsd   velc_record   velc_point
   |            |            |           |             |
velc_lock    futex and lock proofs, ledger, crowd     |
   |                                                  |
velc_arch    system calls and atomics of AArch64 -----+
```

`CRATES` in `proto/build.py` is the exact graph, and a crate gets no library that is not in it:

| crate | imports |
|---|---|
| velc_arch | nothing (on x86-64 there is no such crate: nothing is in it for that machine) |
| velc_lock | arch |
| velc_point | arch |
| velc_record | arch, lock |
| velc_tsd | arch, lock |
| velc_mutex | arch, lock |
| velc_sync | arch, lock, record |
| velc_thread | arch, lock, point, record, tsd, mutex |
| velc_cond | arch, lock, point, mutex, thread |
| velc_entry | all except arch |

Two cycles were found.

* wait used thread (a wait is a cancellation point) and thread used wait (its list lock). The unit
  wait was two things: the mutex, which knows no threads, and the condition, which does. Now thread
  is between them.
* The record of a thread and its list of cleanups were in thread, and used below it. They are data
  without behaviour, and got a crate of their own at the bottom.

What the prototype still calls through C names, because the other side was not moved: the allocation
of stacks, the list of threads, `vm_lock`, `__velc_free`, `clock_gettime`, `pthread_attr_init`,
`__getauxval`, `exit`, `_Exit` and a few of cancellation. Names that assembly uses remain too.
`velc_entry/src/inner.rs` has the opposite: hidden names that units outside still call. Both lists
end with the move of those units.

## 1. The border

`proto/border/lower` and `upper` have one example of each kind, and `border/bad` has ten wrong uses
from above. All ten are refused, on both machines: a postcondition that a closed body would give,
an opaque function without `reveal`, a lemma without `broadcast use`, a token made by hand, used twice,
or of another object, and so on.

### What Verus trusts

`--import name=x.vir` is believed blindly. The file has no digest, no mark that it was proved,
and nothing that ties it to the library given with `--extern`. Also, **Verus writes the file of
`--export` before it proves anything**, so it is there after an error. `proto/border/run.py` keeps
these as negative tests; in each, a false contract passes:

* the `.vir` of a proof that failed, beside a good library;
* the `.vir` of another crate with the same name, beside the true library.

### What the seal checks

`proto/build.py` is therefore a part of what is trusted. For each crate it does this, and no more:

1. Before the run, each crate below, also indirectly, must have a seal that agrees with the files as
   they are now. If not, the crate is refused.
2. It takes the digests (SHA-256) of the inputs: `verus`, `rust_verify`, `z3`, `libvstd.rlib`,
   `vstd.vir`, the driver library of rustc and the `libcore` rlibs of the toolchain; the flags;
   every file under `src` of the crate; the seal of every crate below.
3. It removes the old outputs and lets Verus export to a temporary name.
4. The result counts only if the exit code is 0, Verus reports success and no error, says that the
   entire crate was verified, and has the pinned commit; and if the digests of the inputs are the
   same after the run. Otherwise all outputs are removed.
5. Only then the `.vir` gets its name, and `crate.seal` is written: inputs, the way it was proved,
   and the digests of `.vir`, `.o` and `.rmeta`. What was made with `--no-verify` or with another
   solver never carries a normal proof.

It does not check the environment, a file that a source includes from outside its crate, or the
rest of the toolchain (`libLLVM`, the launcher of rustup). It protects from mistakes and stale files,
not from somebody who writes seals. A release should build from an empty directory; then the seals
only confirm the order.

Tests: a swapped `.vir`, an edit below that is not proved yet, a crate on top of a failed proof, and one on
top of a crate that was only checked are all refused.

### What has to be compared

There are two chains that never mix: rustc on libraries of rustc, and Verus on libraries of Verus.
In each chain the code of a generic or inlined function is made in the crate that uses it, from the
metadata of the crate below. So comparing **the object of every crate** compares also what crossed a
border. `.rmeta` and rlibs always differ (Verus adds its own data) and must not be compared; the
objects are what goes in the archive. An object of one chain must never be linked for the other.

At first the objects were not the same. A module that was private is reachable in a library, and
Verus then emits something for public ghost items, where rustc has nothing:

| cause | in the object | remedy |
|---|---|---|
| a public `spec` or `proof` function, also a method in an impl of a trait | a function that panics | `#[inline(always)]`, as some files of velc-lock already had it |
| a public `ghost enum`: `Entry` in `velc-lock/src/proof/ledger.rs` | `arrow_0` and `arrow_Book_0`, and for their messages two `.data.rel.ro..Lanon`, one `.rodata..Lanon` and `.rodata.str1.1`: six sections more; `.eh_frame` differs since it describes the two functions | the enum is generic with a default, `Entry<C = Counts>`; nothing is made for a generic item that nobody uses |

The two functions come from Verus itself (`builtin_macros/src/enum_synthesize.rs`): it adds an accessor for
each field, and an attribute cannot be put on them. The comparison was not relaxed.

A third effect is not a difference, but a defect: a public function is emitted on its own, with all
its panics. A private function with a remainder, made `pub`, brought an undefined
`panic_const_rem_by_zero` (run 52162080784). It is the caller that proves the divisor. So visibility
has to be the narrowest that works, and an executable function with `requires` should not be `pub`
unless another crate needs it.

## 2. What must be proved again

`proto/change.py` edits a crate, proves it and all above it, and compares the `.vir` files. Seconds of
AArch64, crates one after the other (run 52172003502; x86-64 is about 1.6 times that):

| edit | crates | in full | memory of answers | `--no-verify` | digest without places changes |
|---|---:|---:|---:|---:|---|
| a comment in velc_lock | 8 | 11.0 | 10.0 | 7.5 | no |
| body of a proof | 8 | 11.2 | 10.2 | 7.8 | velc_lock |
| body of an executable function | 8 | 11.0 | 10.2 | 7.5 | no |
| a new private function | 8 | 11.1 | 10.1 | 7.3 | no |
| a contract | 8 | 10.9 | 10.1 | 7.5 | velc_lock |
| an open spec function | 8 | 11.0 | 11.1 | 7.3 | velc_lock |
| **a wrong macro in velc_lock, used only above** | 8 | **refused** | **refused** | accepted | **no** |
| body of a function in velc_mutex | 4 | 5.8 | 5.2 | 3.7 | no |

The digest without places comes from `proto/virdigest`, which reads the `.vir` with the source of
Verus and leaves out the positions in files. The raw file is of no use: the same source gives another
file each time. The digest also changes when only the body of a proof changes, because the file has numbers
that the compiler counts through the whole crate; that is a false alarm, not a danger.

**The digest cannot decide what to skip.** In theory a crate above need not be proved again if the contracts
below did not change. But the macros of a crate below reach the
crates above through the library, not through the `.vir`; whether other things do was not examined. In the experiment, a macro below was given a
false contract: no digest changed, and velc_sync, two steps up, is refused only if it is proved again.

So there are two safe ways:

* prove the changed crate and everything above it. This is the recommendation. It costs little: most of the time
  is the start of Verus and the compiler, not the solver;
* the same with a solver that remembers (`proto/z3cache.py`): the key is the digest of Z3 and of all that it was
  asked since its start. Verus still runs in full. The wrong macro is refused here too. It saves 10 % here
  and would save more in crates with slow proofs. The memory would have to be trusted like Z3.

For comparison, the five shipped units take 12.1 s one after the other (13.0 s in another run) on the same kind of machine, and
prove 595 items, because each proves the shared source again; the crates prove 401.

## 3. Size and speed

The archive was made with the shipped objects, and those of the five units replaced. The ways to cut:

* present: the shipped units, cut by `tools/split_unit.py`;
* proto: the crates, cut in the same way: a member for each public name, and one member for the rest;
* entries: only `velc_entry` is cut, each other crate is one member;
* fine: the crates are cut so that private functions and data have members too;
* all fine: all units of the library are cut so. "Present fine" is this without the crates.

Bytes of text + data, static:

| AArch64 | musl | present | proto | entries | fine | all fine | present fine |
|---|---:|---:|---:|---:|---:|---:|---:|
| empty main | 2620+128 | 29492+252 | 40328+59752 | 49640+59752 | 29500+252 | **4124+236** | 4124+236 |
| mutex | 6180+144 | 32108+252 | 45844+59752 | 49704+59752 | 30920+252 | **9640+236** | 9292+236 |
| thread | 8576+160 | 51040+59752 | 40688+59752 | 49824+59752 | 37820+59728 | **28880+536** | 29364+528 |
| cond, barrier, sem | 14352+160 | 57222+59760 | 57023+59760 | 61302+59760 | 54150+59736 | **42148+544** | 42392+536 |

| x86-64 | musl | present | proto | entries | fine | all fine | present fine |
|---|---:|---:|---:|---:|---:|---:|---:|
| empty main | 1769+8 | 13750+188 | 30828+59888 | 40436+59920 | 13788+196 | **4186+172** | 4186+172 |
| mutex | 5097+24 | 20265+188 | 36140+59928 | 40524+59928 | 19103+236 | **9514+212** | 9138+172 |
| thread | 7679+32 | 36604+59808 | 31188+59904 | 40604+59936 | 28045+59840 | **17020+624** | 17196+576 |
| cond, barrier, sem | 12486+32 | 71075+62009 | 71643+62177 | 76331+62185 | 68467+62113 | **30308+768** | 29977+640 |

On x86-64 the shipped archive is not cut at all today; "present" there is the same units with the cut of
AArch64.

| archive | members | bytes of libc.a | text of libc.so |
|---|---:|---:|---:|
| AArch64 musl / present / fine / all fine | 1349 / 1662 / 1765 / 2805 | 2,782,620 / 2,920,650 / 3,009,244 / 3,605,556 | - / 1,140,824 / 1,140,896 / 1,140,896 |
| x86-64 present / fine / all fine (musl: 2,553,430 bytes) | 1582 / 1681 / 2784 | 3,406,418 / 3,508,616 / 4,183,148 | 1,304,385 / 1,307,393 / 1,307,393 |

Why the present cut fails for crates: a Rust function called from another object is a hidden global, and
the present cut puts all that is not public C into one member. One such name then loads
the whole crate and what that needs. Every function has a section of its own already (it is the default of rustc),
so no flag is needed to cut finer. The finer cut is in `finer()` of `proto/library.py`, made from `split_unit.py` with
four changes. The bytes of each section remain those that Verus emitted.

The first finer cut of all units was **wrong**: programs lost their output and still ended with 0. At exit the
library calls hooks such as the flush of stdio only if they were loaded (a weak reference). The hook had
been separated from the state that it serves, so nothing loaded it. The rule now: writable data that can be reached
from a hook is in the member of the hook. With it the thread tests pass (below).

One codegen unit per member is not possible without `-Z`: rustc divides by module, not by function. One entry
crate per function gives the same as cutting the entry crate, with 66 crates more for these five units, and does nothing for the
crates below (see "entries").

### Speed

Nanoseconds; "crates" is the fine cut. Two runs of nine rounds, on different machines each; runners are noisy, so a
difference in only one run says nothing.

| AArch64, glibc 2.39 | musl | present | crates | glibc |
|---|---:|---:|---:|---:|
| lock and unlock | 12.7 / 12.2 | 10.5 / 9.5 | 9.8 / 9.3 | 4.7 / 5.1 |
| four threads on one lock | 47.6 / 56.3 | 47.5 / 62.6 | 47.9 / 50.7 | 65.2 / 71.9 |
| signal and wait, there and back | 12272 / 14059 | 12179 / 13999 | 12116 / 14089 | 11992 / 13566 |
| create and join | 26872 / 34171 | 33236 / 41165 | 33627 / 41202 | 23741 / 28617 |
| once, done | 2.5 / 2.3 | 0.9 / 0.7 | 0.9 / 0.9 | 1.6 / 1.6 |
| getspecific | 1.4 / 1.5 | 1.9 / 2.1 | 2.2 / 2.4 | 3.2 / 3.7 |

| x86-64, glibc 2.41 | musl | present | crates | glibc |
|---|---:|---:|---:|---:|
| lock and unlock | 4.6 / 10.3 | 5.9 / 10.7 | 6.9 / 10.7 | 5.3 / 2.7 |
| four threads on one lock | 29.4 / 67.3 | 61.3 / 79.4 | 73.2 / 79.3 | 26.5 / 31.5 |
| signal and wait, there and back | 16567 / 12300 | 16694 / 12213 | 16769 / 12223 | 16261 / 12171 |
| create and join | 48896 / 30044 | 54008 / 33739 | 52766 / 33420 | 33272 / 22799 |
| once, done | 1.9 / 0.9 | 1.6 / 0.9 | 1.9 / 1.2 | 1.6 / 0.9 |
| getspecific | 3.1 / 2.0 | 3.7 / 2.0 | 3.8 / 2.7 | 3.8 / 1.8 |

(The first number of "crates" is of the cut "proto", the second of "fine". The code is the same.)

Instructions in user mode, counted by single steps, are exact:

| | AArch64 musl / present / crates | x86-64 musl / present / crates |
|---|---|---|
| mutex lock | 14 / 34 / 35 | 9 / 44 / 44 |
| mutex unlock | 34 / 22 / 23 | 32 / 28 / 29 |
| signal without a waiter | 54 / 41 / 47 | 51 / 48 / 49 |
| once, done | 10 / 9 / 10 | 7 / 7 / 8 |
| getspecific | 6 / 17 / 18 | 6 / 16 / 17 |
| testcancel | 2 / 10 / 11 | 3 / 9 / 10 |

So an entry is one jump. Where that matters, `#[inline]` on the function below puts it into the entry
(`proto/inline.py`): once and getspecific are then as in the present velc. For the unlock of the mutex on AArch64 it is
worse (25 instead of 23). It should be used function by function, with a measurement.

## 4. Replacing functions

The rule is that of `tests/aarch64/archive`, read from libc.a of musl: `f` can be replaced one by one if its symbol is weak, or if its member
defines no other public name. By this rule 1,155 of the 1,491 functions that both libraries have on AArch64 can be replaced, and 1,153 of 1,494 on
x86-64. The lists are in `proto/replaceable/`. All 66 public functions of the prototype are among them.

A stronger check is by pairs: the program defines `f` and uses `g`, for each `f` of the 66 and each `g` of all. It links if no member that is
loaded has a strong definition of `f`. `proto/symbols.py` computes this for every pair and links 17,160
programs on each machine to check the computation; there was no contradiction.

* No pair links with musl and not with the crates. 88 pairs link only with velc.
* Inside libc, 19 functions reach a public name in other places than in musl: exactly those of the present velc.
  In most, musl uses the public name and velc does not (aio, cancellation helpers). The other way, `timer_create` calls
  `pthread_join`, and 15 functions call `pthread_setcancelstate`; musl has `__` names there. The move did not change these.
* On x86-64, 91 functions elsewhere in the library can be replaced only with musl (long double, `asprintf`, ...).
  That is so for the present velc with this cut, too, and has nothing to do with the crates.

Two old defects were found, which **break the rule that a C-standard function calls no public name outside the standard**:
`cnd_timedwait` reaches the public `clock_gettime` (musl calls `__clock_gettime`), and `thrd_create` the public
`pthread_attr_init` (musl does not call it). A C program with a function of its own of such a name gets it called by
libc. Both are in the shipped units and were left, since only moves are allowed here; as crates, both become imports.

## 5. Names

* libc.so shows the same names as before (1,645 on AArch64, 1,648 on x86-64), none of them of Rust or `__velc_`.
* libc.a has 82 (AArch64) and 68 (x86-64) mangled names, all hidden. Hidden is not local: the linker still
  joins them with those of a program.
* A Rust name has the crate name, a hash and the path. The hash is made of the crate name, `-Cmetadata` and the version of the compiler; the type
  of the function is not in it. A program with its own crate `velc_mutex` and a function `mutex_lock`, compiled without
  `-Cmetadata` by the same compiler, gets the same name. It links **without an error**, and then libc uses
  the function of the program: exit 1 or a crash.

| remedy | result |
|---|---|
| `-Cmetadata=velc` for all crates | both orders of linking work; the bytes are still what Verus emitted. **Recommended.** |
| rename `_R...` to `__velc_R...` in the archive | works too; it is one more step that changes the objects after the proof |
| make them local | not possible together with question 4: members need each other's names |

cargo always gives `-Cmetadata`, so its crates do not collide by accident. A Rust program with std (target musl) links and runs with
every variant.

## Tests of behaviour

The thread tests of `tests/aarch64/threads` give the output of musl with present, crates, fine and all fine on
AArch64. On x86-64 all pass but `stack`, which crashes in `sscanf`. The cause
is the cutter, `tools/split_unit.py`, and not the library. "Present" in this document means the present units after this
cut; the x86-64 archive that velc ships is not cut, and passes the test. For a private symbol in the middle of an assembler section
the cutter wrote "start of the section + offset". In a reference through the global offset table the addend counts from the slot, so
`sscanf` with `%Lf` called what it read behind the slot. This was missed here because every library that was compared had been cut. On AArch64
no reference of this kind exists in the units. The repaired cutter and a check that finds the mistake are on the branch `fine-cut`.

**Two of the runs quoted here are red**, both in the x86-64 job:

| run | what failed |
|---|---|
| 52170854253 | only `stack` on x86-64, with every library: present, crates, fine and all fine; all four were cut with the mistake described above |
| 52167441190 | `stack` on x86-64 with every library that was tested, and the first, wrong cut of all units, which lost the output of nearly every test on **both** machines (question 3) |

In 52167441190 the AArch64 job is green although that cut failed there: the script
sent the test through a pipe, and the shell lost the failure. The next version of `proto/library.sh` has no such pipe. The sizes of "all fine" and "present fine" above are of the later run, with the repaired cut.

The other suites, the qualification and libc-test were not run with the new library.

## Was it only moved?

`proto/moved.py` compares every item before and after: of 1,079 items 1,054 are the same. `external_body` is 67 before and after,
`uninterp` 17 and 17; there is no `assume`, `admit` or `assume_specification`. It does not look at visibility, at
`extern "C"` and `no_mangle`, at `use` lines and at inline marks of ghost functions. The changed items were read one by one:

| item | change | reason |
|---|---|---|
| `arm_exit` | no `unsafe` | the exit word was an extern static, now it is an imported Rust `static AtomicUsize` |
| `__pthread_cond_timedwait` | no `unsafe` around `__pthread_testcancel` | it is a safe Rust function, and was called as a C function |
| `count_in`, `count`, `let_go` (mutex) | the path in `hide(...)` | the module is now in velc_lock; it is the same function |
| `call_once` | in the entry crate; argument is `Init(run)` | `Init` is a transparent wrapper of the function pointer |
| 8 `global_asm!` with `.hidden`, `.weak`, `.set` (cancel, cancel_lease, cancel_modes, names, sync, tsd, robust, wait) | divided, beside their entries | the alias `__pthread_setcancelstate` is gone; nobody used it |
| 5 `extern "C"` blocks (cancel_modes, thread, sync, c11, wait) | shorter | what they declared is imported |
| the block with `_Exit` | in two crates | both use it |
| 2 layout assertions (thread, wait) | divided between the crates | all conditions are kept |
| `Cleanup` and `CleanupFn` in sync | gone; those of velc_record are used | a second definition of the same `repr(C)` type. Its assertion of alignment 8 is gone; size 24 and the offset of `next` are still asserted |
| `Entry` (ledger) | generic with a default | see question 1 |

None changes behaviour, a contract or a proof.

## Rules for the whole library

**Crates.** Few, by layer; a crate is what is proved and changed together. Dependencies go down and are in one list that
the build enforces. A cycle is resolved in this order: divide the unit where only a part of it takes part in the cycle; move
data without behaviour down; if two units really need each other, one crate. Never a C name, except the malloc family.

**Entries.** One crate, or one for each family, with the C names and nothing else: signature, call, alias. A contract stays on the entry
where it has one now. A C-standard function never calls a non-standard public name; it imports. `#[inline]` below only with a
measurement.

**Visibility.** The narrowest. Public ghost functions are `#[inline(always)]`, public ghost enums generic.
Macros that expand to unsafe code or contracts are used above, so they are part of the contract of their crate.

**Cutting.** One object per crate, compiled once, cut into one member per section, with the hook rule. `-Cmetadata=velc` for all crates.

**What CI compares.**

1. each crate's object from rustc and from Verus, byte by byte, in chains that do not mix;
2. the seals, from an empty directory for a release;
3. the negative tests of the border, so that an update of Verus that changes them is seen;
4. the sections in the archive against those of the objects;
5. replaceability against musl, and the names of libc.a and libc.so;
6. the sizes of the small programs, with a limit for each.

Number 4 does not exist yet.

**Order of the move.** First the finer cut, for the present units: "present fine" shows that it brings most of the size
at once and needs no crates. Then unit by unit from below.

## Open risks

* The cutter becomes more important. A mistake can be silent, as the lost output showed. It needs a check of its own
  (rule 4) and all suites, on both machines, before it is used.
* The seal is our own code in the trusted part. Verus could do this itself; that would be worth a report to its project.
* Only 5 of about 120 units were moved. Units with much state of the process (stdio, the loader, malloc) may have cycles of another kind.
* The size is not yet that of musl: 1.5 KB more for the empty program on AArch64 and 2.4 KB on x86-64; a program with a thread has 28.9 KB against
  8.6 KB. The rest is in units that were not moved, and was not analysed.
* On x86-64 the lock was 1 ns slower than the present one in one of two runs, with the same number of instructions for lock and one more for unlock.
* The remedies for ghost items depend on what this version of Verus emits. The comparison of objects finds a change.
* The cutter of this branch still has the mistake that makes `stack` crash on x86-64. Use the one of `fine-cut`.

## How to run it

On a runner, through the light workflow (`tools/lab/work.sh`):

| command | what |
|---|---|
| `script 'bash proto/first.sh; bash proto/change.sh'` | prove and compare all crates; the border; the experiments of question 2 |
| `command 'bash proto/library.sh'` | the libraries, symbols, sizes, instructions, collision, thread tests, speed |
| `command 'ONLY=symbols bash proto/library.sh'` | question 4 and 5 only |
| `python3 proto/moved.py` | what changed against the shipped source (any machine) |

`proto/build.py --out DIR --vstd DIR [--verus DIR] [--target T] [CRATE...]` is the build itself; without `--verus` it only compiles.
The final runs are 52173830043 (proofs, border, changes) and 52173907536 (symbols). Runs 52167441190 and 52170854253 (sizes, speed, tests; both red, see "Tests of behaviour")
are of earlier commits; after them only the seal, the experiments, the `Entry` type and the printing of the list changed.
