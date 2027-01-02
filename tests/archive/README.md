# The archive of the library

`tools/split_unit.py` cuts the object of each unit into members, one for each section that
code or data has. `tools/archive_check.py` compares the result with the objects. It shares
no code with the cutter. A crate that the units import, such as `velc_base`, is cut and compared like a unit.

| | |
|---|---|
| `wrong.py` | wrong archives and units, which the checker has to refuse |
| `hooks.py` | links one program for each function that needs an optional function |
| `needs.py`, `needs.c` | run programs that need an optional function, and compare them with musl and with the whole units |
| `relink.sh`, `throw.cc` | join members with `ld -r`, then a C++ program throws and catches with them |
| `foreign.py` | names of Rust in the members |
| `size.py`, `sizes.json` | the size of small programs |
| `survey.py`, `survey.c` | native, two-layout file-backed sizes against musl for isolated callers |

Run `python3 tests/archive/survey.py MUSL_PREFIX VELC_LIB [ROOT...]` on
native Linux or request `suites static-survey` with `tools/lab/run.sh`.
Compare the `file` column (allocated executable, read-only and initialized
writable sections), not ELF file length. BSS and unwind are reported separately;
unwind is already included in `file`. The ordinary archive size gate is unchanged.
For attribution, add `--attribution` or request `suites static-attribution`.
`input` attributes linker-map bytes to archive members and explicit fill;
`symbol` gives sized symbols with equal-address aliases grouped. Symbol
rows are not an accounting total: unnamed bytes and overlapping symbols
are possible. `residual` is the difference between section bytes and the
recognized input-map bytes.

`wrong.py`, `hooks.py` and `needs.py` make their wrong archives with functions of the cutter.
Only the checker, the linker and musl judge them.

## A program that suddenly has 4096 to 4112 bytes more

On AArch64 look first for `linker stubs` in the link map (`-Wl,-Map=FILE`). They are the workaround for an erratum of
the Cortex-A53, which gcc asks `ld` for: an `adrp` at 0xff8 or 0xffc of a page can bring a page of stubs. Only the
chance of the address decides, for musl too: 16 of 1024 shifted layouts of `programs/thread.c`, 8 to 20 with velc.
`-mno-fix-cortex-a53-843419` links without it and shows the real size.

## Optional functions

Some units call a function only if the program has it. They bring a weak default that does
nothing, and another unit has the strong function, the hook. The linker loads the hook only
if something else asks for its member, so a program that needs it and does not get it is
wrong without any message.

The cutter puts a hook together with the state of its unit that it can write. That is
enough if each function which gives the hook something to do uses the same state. It is not
enough if the hook gets it through a pointer, an argument or the record of the thread. For
each hook the question is whether this can happen. If it can, the code that gives it something
to do has to refer to the hook, and a hook without any state has to have such a reference:

| hook | default in | what gives it something to do | can it arrive in another way? |
|---|---|---|---|
| `__velc_lctrans` (mb) | core, regex, getopt, netdb, strftime | a locale with a file, made by `newlocale` or `setlocale` | **Yes.** `strerror_l` gets the locale as an argument, `strerror` after `uselocale` from the thread. The state of the hook is only the global locale. So `locale_map::find`, the one place that maps a file, refers to the hook. musl has both in one file |
| `__velc_run_exit_hooks` (runtime) | velc_thread | a callback from `atexit` or `__cxa_atexit` | No. Both push on the same stack, even in constructors. Quick exit and fork share only its gate, in velc_thread. The shared library always has the drain, including for later loads |
| `__velc_stdio_exit` (stdio) | runtime | a stream with text to write, or to give back | A stream is an argument, but each stream comes from a function that puts it into the list of streams, or is `stdin`, `stdout` or `stderr`. The hook uses this list and these three |
| `__velc_stdio_fork_gate` (stdio) | process | a lock that another thread has: of the list or of a stream | As above. The gate finds the streams by the list |
| `__velc_robust_cleanup` (wait) | thread | acquisition, including relocking after a condition wait | The list is in the thread record. All lock entries reach registration, which refers to the drain even if Linux refuses registration. Private recursive and error-checking mutexes can also be listed: it is not enough to look for robust attribute setters. |
| `__velc_tsd_destructors` (velc_thread) | thread | `pthread_key_create` or `tss_create` installs a destructor | Values live in the record, but every registration uses the same key table as the destructor loop. This includes keys used by a timer between callbacks. |
| `__velc_dl_thread_cleanup` (dl) | thread | `__velc_dl_post` publishes a diagnostic | **Yes.** The buffer is in the thread record, so the publisher refers to the hook. Without the publisher in a static link, the exit path resolves to the weak default but skips the call because the slot is zero. |
| `__velc_threads_enter`, `__velc_threads_leave` (runtime, x86-64 only) | thread | `__velc_ld_begin` activates interpreter TLS | **Yes.** Interpreter startup refers to both strong gates. The small static thread link uses the weak no-ops. The AArch64 archive keeps the existing unconditional definitions. |
| `__velc_stdio_thread_end` (stdio) | thread | a stream that the thread has by `flockfile` or `ftrylockfile` | **Yes.** The list of these streams is in the record of the thread, and the hook has no variable at all. So `hold`, which puts a stream into the list, refers to the hook |
| `__velc_aio_close` (aio) | runtime | an operation on the descriptor | The control block is an argument, but only `aio_read`, `aio_write`, `aio_fsync` and `lio_listio` start an operation, and they count it in the state of the hook |
| `__gettextdomain` (textdomain) | cat | the name given to `textdomain` | No. It is in one variable, and the hook returns that |
| `__velc_gettext_fork_gate` (cat) | process | the lock of the catalogues | No. The lock is known by its name, also in textdomain |
| `__velc_locale_fork_gate` (mb) | process | the lock of the list of locales | No. A locale has no lock of its own |
| `__velc_mntent_fork_gate` (mntent) | process | the lock of the buffer of `getmntent` | No. The stream is an argument, but the lock is not in it |
| `__velc_syslog_fork_gate` (stdio) | process | the lock of the connection | No |
| `__velc_timezone_fork_gate` (timezone) | process | the lock of the rules | No. `localtime_r` writes to its argument, but the rules are in the unit |
| `__velc_alloc_fork_gate` (velc_alloc) | process | the locks of the allocator | No. A block is an argument, but it comes from a function that uses the same table of classes |
| `__velc_abort_fork_gate` (velc_thread, signal module) | process | the lock of `abort` and `sigaction` | No |

The interpreter is not in the archive. It supplies `__velc_startup_images` in every shared link,
so each thread copies the initial modules. Static and static PIE use a zero return and still copy
PT_TLS from the program itself.

A reference to a hook by its name is not enough. If the linker already has a default from
another member, for instance with `strerror`, it is content with that and does not look for
the hook. So where a unit refers to its own hook, the cutter uses another, hidden name of
the same place, which only the member of the hook defines. The checker follows only names
that have one definition.

The end of a thread needs the most from elsewhere, and finds all of it by the record of the
thread, so the rule of the cutter is not enough for it. Streams, keys, the mutex list and the
text of `dlerror` are optional; see the table. Without the publisher in a static link,
velc resolves the diagnostic hook to the weak default but skips the call because the slot
is zero. For a nonzero slot, the strong hook frees the private buffer before TLS teardown.
musl 1.2.6 calls its hook at each ordinary thread exit and drains the retired list on the next
diagnostic.

Special mutex release is a separate member reached by unlock and condition waits, not by
thread creation, initialization or lock alone. It cannot depend on a local attribute setter:
a process can acquire a shared PI or robust mutex initialized by another process. `hooks.py`
checks both sides of that boundary without section garbage collection.

`hooks.py` also links each host lookup on its own. Forward calls must bring in
`__velc_lookup_name` but not `__velc_reverse_name`, and reverse calls the opposite,
even though the static-buffer entries share the same retry loop in the source.

Static TLS is part of the thread mapping, including in static PIE. Like the startup hooks,
`__velc_tls_images` has its strong definition only in the interpreter, not in the archive.
Every shared program gets it, including one which loads its first TLS module after creating
threads. It covers allocation, partial failure, an abandoned child and normal thread exit.
The interpreter supplies it at link time, outside the archive and its `NEEDS` check.
`tests/aarch64/dynamic/cases.py` exercises TLS in loaded modules and newly created threads.

`NEEDS` in `tools/archive_check.py` has the functions of the third column. The checker
follows the undefined names from each of them, and from each piece of state of the hook, and
the hook has to be among what is loaded. The list itself is read from the source: nobody
proves that a function which is missing there needs no hook. `needs.py --wrong` requires a
runtime difference for every hook in `NEEDS` except `__velc_robust_cleanup`, because Linux can
recover a robust mutex itself, and the two gates of thread creation (`X86_HOOKS`), because only the
startup of the interpreter turns them on. For these, `wrong.py` checks that the archive checker
rejects the missing drain edge and the missing edges from the interpreter's startup.
