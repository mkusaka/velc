# The structure of velc

The 139 units and 13 shared folders of `crates/` become 14 crates on four layers. This page is
the decision; the moves follow it step by step. The tables are in
[porting/structure](porting/structure):

* `assignment.tsv` has one row for each unit and shared folder, and one for each file, function or static
  that goes elsewhere than its unit;
* `public-calls.tsv` has the functions that call another public name, each with its file: as musl does, or until their unit moves;
* `crates.tsv` says which crates each crate may use, and the order of the modules of `velc-thread`.

`tools/structure/map.py check DIR` reads these tables, the source, and the unit objects in `DIR`. Every build for
x86-64 (`tools/build.sh`) and the group `verify` for AArch64 (`tools/aarch64/check.sh`) run it. It fails if

* something has no crate or two, or a row names something that does not exist;
* an edge goes to a crate that is not allowed, or in `velc-thread` to a later module;
* a step needs a later one;
* two crates define the same name and it is no hook, or a hook has only one definition;
* a row puts something into `velc-misc` without a reason;
* a call in `public-calls.tsv` is not in the function and file of its row any more, or the row is not of one of the two kinds.

It also has to refuse 23 tables with one planted error each. So a new unit needs a row before it can be integrated.

**[P]** marks what was measured with a prototype of five units (cancel, tsd, wait, thread_sync_extra and
thread as ten crates); other units may differ.

## Rules

1. Dependencies go down. An `import` in Rust connects crates, never a C name; `extern "C"` is only in
   `velc-c`, with the exceptions below.
2. One object for each crate, and a member of the archive for each section. The bytes stay those that Verus
   emitted, and rustc has to emit the same for every crate. `tools/crates.py --objects` puts the sealed object of
   a crate beside those of the units, and from there on the archive, `libc.so` and all checks of them have it like
   a unit, under the name `velc_base`. A function that a crate and a unit both define is refused.
3. All crates get `-Cmetadata=velc`. Without it a crate of the same name in a program can replace ours without
   an error **[P]**.
4. The narrowest visibility. Public `spec` and `proof` functions are `#[inline(always)]` and public ghost
   enums generic with a default, or the two objects differ **[P]**.
5. Verus believes the `.vir` of a lower crate without a check, so the build seals each crate.
6. After a change the crate and all above it are proved again. Nothing decides that less is enough: a changed
   macro is not in the `.vir` **[P]**.
7. A move changes no behaviour, no contract and no way in which a trusted place is written.

## Crates

| Layer | Crate | Holds | Uses | Lines | Proved again | Trusted | State |
|---|---|---|---|---:|---:|---:|---|
| 1 | `velc-base` | system calls, errno, the clock, memory of a C caller, blocks of `malloc` as values, auxiliary vector, `environ` | - | 5,000 | 167,968 | 56 | process data, 85 bytes |
| 1 | `velc-lock` | lock protocols with their proofs | base | 3,113 | 115,643 | 37 | the locks on memory maps and the list of threads |
| 1 | `velc-bytes` | memory, strings, `ctype`, sorting, integers, taking numbers apart | base | 13,168 | 141,042 | 255 | `strtok`, one CPU level |
| 1 | `velc-boot` | what runs before relocation, `crt1.o` | base, inline only | 784 | 784 | 8 | none |
| 2 | `velc-alloc` | the allocator | base lock | 2,565 | 112,530 | 27 | its classes, 59 KB |
| 2 | `velc-thread` | mutexes, threads, TLS, conditions, cancellation, signals, start and exit | base lock alloc | 15,464 | 109,965 | 74 | thread, key, exit and signal state |
| 2 | `velc-os` | calls of the kernel, processes, directories, sockets, aio | base lock bytes alloc thread | 18,636 | 94,501 | 94 | named semaphores, aio, fork handlers, `random` |
| 3 | `velc-text` | locale, wide characters, number parsing, time | base lock bytes alloc os | 20,325 | 75,865 | 55 | locale and time zone |
| 3 | `velc-stdio` | streams, printf, scanf, syslog | base lock bytes thread os text | 15,842 | 55,540 | 124 | streams |
| 3 | `velc-net` | addresses, resolver, network databases | base bytes thread os text stdio | 8,860 | 8,908 | 44 | static results |
| 3 | `velc-misc` | users, trees, `glob`, regex, iconv, options, hashes, `dlerror` | base lock bytes alloc thread os text stdio | 22,500 | 30,838 | 93 | static results, `optind` |
| 3 | `velc-math` | functions of numbers | base bytes | 33,373 | 33,421 | 0 | `signgam` |
| 3 | `velc-ldso` | interpreter and `dlopen`, only in `libc.so` | base bytes alloc thread os stdio misc | 8,290 | 8,290 | 52 | list of objects |
| 4 | `velc-c` | the C names | all but boot and ldso | grows | itself | - | none |

"Proved again" is the lines of the crate and of all above it. "Trusted" counts `external_body`, assumed
specifications and assumed ghost values in the ledger. `unsafe` and assembly are apart in `sizes.tsv`;
`velc-math` has 0 here but 337 `unsafe` and 214 places of assembly. A crate may use one of its own layer only
if that stands above it in this table. The numbers are of the commit that changed them last and are not checked.

The 17 units for x86-64 only and `quad` for AArch64 only are all long double. They go into `velc-math` behind
`cfg`: nobody uses them alone, and an own crate would be empty on the other machine.

A change means to prove the crate and all above it **[P]**, so nothing stands below others without need:

* `velc-math` is below the entries only. Reading numbers needs a few parts of it (`fenv.rs`, `scale`, the
  software binary128); they go to `velc-bytes`.
* `iconv` and `regex`, 11,000 lines, go to `velc-misc`, because no other unit uses them.
* What stands lowest changed less: of the 341 commits to `crates/` so far, 37 touch the shared folders of
  `velc-base`, 24 those of `velc-lock` and 19 the units of `velc-bytes`, but 87 those of `velc-thread` and 64
  those of `velc-stdio`.
* `velc-lock` and `velc-bytes` are apart, so a change of one does not prove the other again.

### Modules of `velc-thread`

The size does not depend on the number of crates **[P]**, so the threads are one crate. Then the compiler no
longer refuses a call from the mutex up to the thread. `map.py` does: each module may only use the ones before
it.

record, cancel, process, mask, sigwait, signal, attributes, keys, mutex, thread, once, condition, rwlock,
scheduling, jump

The unit `wait` is divided: its mutexes stand below the thread and its conditions above.

### What goes into `velc-misc`

It must not become the place for whatever is left. A unit goes there only with a reason in `assignment.tsv`, which
`map.py` asks for. Everything there now is used by programs only, or reads files through streams.

## C names

`extern "C"` is in `velc-c`, with these exceptions:

1. **malloc family.** Called by its public name, joined by the contract in `velc-base`. The ten names stay in
   `velc-alloc` as they are, a hidden one and an alias: with plain `#[no_mangle]` functions the compiler puts the
   body of `aligned_alloc` into `memalign`, which then goes past the `aligned_alloc` of a program.
2. **Copies that the compiler makes** (`memcpy`, `memset`, ...). A program's own `memcpy` is used by libc, as
   in musl.
3. **Hooks**, listed in the `hook` rows of `assignment.tsv`. A private hook has a weak fallback that a strong definition can replace.
   For instance, `exit` uses a hook to flush streams. An import would load stdio into every program. musl
   does the same. No other hook may be added without a row. The public hooks, `dlopen`, `dladdr` and
   `dl_iterate_phdr`, have a small version in `libc.a`.
4. **Public data names** (`stdin`, `environ`, `optind`, ...). They stand with their state, because an alias
   cannot point into another object.
5. **Names between assembly and Rust**, and the entries of `velc-ldso`, which is not in `libc.a`.

### Entries

* One crate `velc-c`, one file for each C header, one function for each name.
* The [proof map](porting/proof-map.tsv) marks ordinary Rust entries for each target. The
  [summary](porting/proof-summary.md) counts entries where that is the only safety gap.
  `velc-c/src/wchar.rs` shows how to bring an entry into `verus!`: `#[verifier::assume_unsupported_attributes]` lets Verus
  take `#[unsafe(no_mangle)]`, and the entry has the `requires` of the function that it calls, about the pointers
  of the C caller. In `velc-bytes/src/wmem.rs`, `wmemchr` and `wmemcmp` use `show` to borrow `Cells` for those reads.
* So an entry moves in two commits: first as ordinary Rust with the move, then into `verus!` with its
  contract. The second needs that the Rust function has a contract; for the others the entry stays outside,
  and the proof map shows it.
* rustc gives each function its own section and the cutter makes a member of each section **[P]**; `verus!`
  changes nothing of that. Aliases (`.weak`, `.set`) stay in `global_asm!` beside the entry, outside `verus!`;
  they need the same object, so an alias is never in another crate than its target.
* An entry calls another public name only where musl does so: a program with a function of this name reaches both,
  as with musl. `public-calls.tsv` lists each pair: `wcsdup` calls `wcslen` and `wmemcpy`, `ldexpl` calls
  `scalbnl`, and `tempnam` and `get_current_dir_name` call `strdup`. `tools/archive_check.py` refuses an entry that
  names any other public function, except the family of malloc and the copies that the compiler makes, and one that does not call what the list says. `map.py` lets a unit below call an
  entry only by this list. In musl `ldexp` calls `scalbn` and `scalblnl` calls `scalbnl` too; ours never did, and only a
  program with a function of its own named like one of the library could see it, which C11 7.1.3 leaves undefined.
* `getenv` stays a call by its C name in every unit that reads the environment, though its search is in `velc-base`: musl
  calls the public function too, so a static program with a `getenv` of its own, such as bash, serves the library with it.
* A unit may have made such a call where musl makes another. A move leaves it, and its row names the unit instead of the
  source of musl. When the unit moves, a commit of its own takes the Rust function, and `map.py` refuses the row that is left.
  Now this is `glob`, which copies each component with `strndup`; musl copies the whole pattern with `strdup`. No entry of
  `velc-c` may make such a call.
* **Two public names are in one member only if they are in one object of musl.** A program may have a function of its
  own for one of them and use the other; with both in one member it would not link. LLVM joins two functions with the same
  instructions into one with two names, and `ldexp` and `scalbn` would be such a pair if the body of both stood in the entry.
  `tools/archive_check.py` compares every member with `musl-map.tsv`.
* Variadic functions keep their few lines of assembly in `velc-c`, in front of a proven function with a `va_list`.
* Functions that are only assembly, mostly long double on x86-64, get an entry like all others. Where the jump
  can be measured, as perhaps for `sqrt`, `fabs` and `lrint`, their assembly stands in the entry itself; they
  never keep a public name in `velc-math`.

Without `#[inline]` an entry is one jump, on x86-64 through an address in memory: 4 or 6 bytes and about 0.3 ns for each
call. A function that only its entry uses is `#[inline]` in its crate, with the private helpers that it needs, and then the
entry has the instructions that the unit had. This was measured with wmem, dup and scale. `ldexp` and `ldexpf` are the
exception, for the reason above.

## The eleven edges of the cycles

| Edge | Solution | Reason |
|---|---|---|
| `scan` -> `stdio` | same crate | a scan reads the buffer of the stream |
| `signal` -> `stdio` | move `__assert_fail` to `velc-stdio` | it prints; nothing else in `signal` does |
| `thread` -> `wait` | divide `wait`: the mutex below the thread, the condition above; all are modules of `velc-thread` | the end of a thread frees its robust mutexes, and a wait can be cancelled **[P]** |
| `dirfd` -> `procfd` | same crate | both are plain calls |
| `hypot80` -> `x87round` | same crate | both are long double |
| `netdb` -> `resolver` | same crate | one lookup in two files |
| `core` -> `mb` | move `translate.rs` to `velc-base` | it is only the caller's side of a hook |
| `runtime` -> `thread` | `cancel_state.rs` moves down, before the unit; same crate | it is data of the thread record without behaviour **[P]** |
| `crypt` -> `cryptmd5`, `cryptsha256`, `cryptsha512` | same crate | one function chooses among them |

The layers need more moves than the cycles, because other edges went upwards too. All are rows; the larger ones:

| What | To | Reason |
|---|---|---|
| errno, plain `read`/`open`/`close`, `getenv`, auxiliary vector | `velc-base` | used below the threads |
| `vdso.rs` and what `__clock_gettime` does (done) | `velc-base` | timed waits. The C entry stays in `velc-posix` until `velc-c` is there |
| words of the locks on maps and threads (done) | `velc-lock` | a word stands with its protocol |
| the mode of identity changes (`threads::MODE`, done) | `velc-lock` | a flag without a protocol: no proof reads it. It stands with the list of threads, whose creation sets it |
| `read`, `write`, `close`, `dup`, ... of `runtime` | `velc-os` | start code does not need them |
| `sockets.rs` | `velc-os` | `syslog` and `mq_notify` need sockets, not the resolver |
| `getdate`, `initgroups` | `velc-misc` | they read files |
| `herror` | `velc-net` | needs the texts of the resolver |
| `fenv.rs`, `scale`, software binary128 | `velc-bytes` | reading numbers needs them |

## Before relocation, and before thread data

| Stage | Has | May use |
|---|---|---|
| own relocation: `velc-boot`, stage 1 of `velc-ldso` | nothing | itself and inline functions of `velc-base`: no table of addresses, no static with an address |
| stage 2 of `velc-ldso` | own addresses | `velc-ldso` and system calls of `velc-base` that return the kernel's number: errno is thread data |
| after `__velc_ld_begin` or `__libc_start_main` made the first thread | all | what `crates.tsv` allows |

* `velc-boot` is a crate of its own because of this: its object must have no address to relocate and no
  undefined name except the start function, which is a simple check of one object.
* `velc-ldso` is one because it is only in `libc.so`. Its stage 1 cannot be checked by crate.
* `tools/early.py` checks both: it follows the relocations from `__velc_relocate` and `__velc_ld_relative`.
* The start of the process is not a crate. It makes the first thread with the code that makes the others.

## Inlining

By default an entry of a function with other users jumps, and nothing is `#[inline]` for speed without a
measurement: for the unlock of a mutex it was worse **[P]**.

| Path | Inline |
|---|---|
| all | system call, errno, address of the own thread record: always, they are a few instructions |
| `memcpy`, `memset`, `strlen` and the like | the body goes into the entry; Rust callers import the function |
| `malloc`, `free` | the first steps of the class lock from `velc-lock` into `velc-alloc`, and the fast path into the entry; measure |
| `getc`, `putc`, small `fread`/`fwrite` | test for "one thread only" and the stream lock from `velc-lock` |
| mutex, `once`, thread keys | function by function; `once` and `pthread_getspecific` gained **[P]** |

## Order

Before the first crate two things are on main:

* the finer cut of the archive for the present units, on both machines, with a check that the cutter lost no
  section, and the hook rule (state that a hook reaches is in the member of the hook). It gives most of the
  size without any crate **[P]**. Without it, a hidden name that a remaining unit still needs loads a whole
  crate. All suites have to pass with it: an early version lost output silently;
* the build that seals each crate, for both machines.

Each step can be tested and integrated alone, and needs only itself and earlier steps. Units that have not
moved call what has moved through hidden names in `velc-c`, which go when their last caller moves. No step
changes behaviour.

| Step | Moves |
|---:|---|
| 1 | `velc-base`: shared folders first, then the process data of `runtime` as a second commit |
| 2 | `velc-lock` |
| 3 | `velc-bytes` with wmem, dup, scale, and the first entries |
| 4 | `velc-boot`, `velc-alloc` |
| 5 | `cancel_state.rs` cancel tsd pattr runtime signal sigmask sigwait jump |
| 6 | wait (mutex) thread thread_sync_extra wait (condition) thread_meta sync |
| 7 | process clone random namedsem env rng execpath spawn |
| 8 | posix linux fsmeta fsstat filexfer xattr vector event inotify memadvice |
| 9 | dirfd procfd termios makeshim temp tmpname tmpfile ipc msg cpuclock, `sockets.rs` |
| 10 | identity setxid sysadmin posixmq postimer mqnotify aio sem confquery |
| 11-15 | `velc-math` in five parts; possible any time after step 3 |
| 16 | mb mo wctype fnmatch intparse wintparse strtod, rest of `core` |
| 17 | civil timezone strftime strptime cat textdomain pleval |
| 18 | stdio scan |
| 19 | net netdb resolver ifaddr protocol |
| 20 | accounts shadow mntent glob ftw wordexp legacy getopt |
| 21 | search avl crypt cryptmd5 cryptsha256 cryptsha512 subopt dl iconv regex |
| 22 | ldso |

The seven long double names that are in `velc-bytes` on x86-64 and in `velc-math` on AArch64 (`scalbnl`,
`copysignl`, ...) are joined after the moves, because that changes code. Until then their entries have a
`cfg`.

### Vertical slices

Since 30 December 2026 the table above is the order in which a unit moves when it moves, not a list to finish first. Moving
units alone changed neither speed nor what is proved of a C function. New moves of leaves have stopped; those under way end.

Work now follows one path of a program from the C entry down to the kernel: stream output, allocation, mutex and condition
variable, process start and exit. A slice

* measures time, instructions and linked size against musl and glibc before the first change, on both targets;
* moves only the units that this path needs;
* removes the largest measured cost, and gives the entries of the path a contract as far as no new trust is needed;
* ends when nothing on the path is slower than musl without a measured reason, or when the next step needs new trust or a
  decision of the owner. The entries that stay partly proven are listed with the missing contract.

Tools that count proofs may name too many callees, never too few. A finer resolution of names in `proof_map.py` was tried
and removed: it changed no verdict and could raise one wrongly.

### A shared folder on its way

A shared folder is included by up to 80 units, too many for one step. So its crate includes it first, and the units
change from `#[path]` to the import in groups. Until the last one, the folder is compiled both ways. `shared` in `crates.tsv`
names it: `tools/crates.py` counts its files as those of the crate, `verification/static.py` records what they trust, and `map.py check` lists the units that
still include it. If there are none any more, the check fails until the files are in the crate.

The folder may already be that of the crate, as `velc-lock` had it until its last user imported it. A file compiled both ways must not define a static: the
library would have two, and two threads could take two different locks for one. `map.py check` refuses it, so the
five words of `velc-lock` moved after that. A `Lock` of a unit and one of the crate are two types; no proof about one speaks of
the other.

A function that makes a right from nothing, such as `live_marked`, may be `pub` in `velc-lock` because units call it.
`live_signed` is private to the signed lock and supplies its live invariant, including the slot binding when present.
`static.py --makers` lists the files that name one and refuses any other.

`tools/structure/moved.py source REVISION` lists every item that a commit moved, marked, changed, added or removed.
`moved.py objects BEFORE AFTER` compares the unit objects, function by function. Both belong to the review of a move.

## Open until measured

| Question | Now | Measure | Then |
|---|---|---|---|
| Is one crate of entries too slow to prove? It is proved again after every change, and nobody has tried 1,600 entries. | one, `velc-c` | its time after steps 3 and 10 | divide by families of headers only if it is the slowest job |
| Are `velc-math` and `velc-misc` too long? Their units are proved side by side today. | whole | their time after steps 15 and 21 | long double out of `velc-math`; `iconv` and `regex` out of `velc-misc` |
| Can the jump to a short assembly function be seen? | an entry with a jump | `sqrt`, `fabs`, `lrint` and the like, first in step 11 | the assembly stands in the entry |

## What the check does not see

It reads names, not types: a type or constant that moved code uses from its old unit appears only at the move.
Methods with the same name in one folder are not followed.
