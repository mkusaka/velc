#!/usr/bin/env python3
"""Check shipped code with Kani, whether or not Verus also checks it.

usage: bounded.py --arch aarch64|x86_64 --kani DIR --vstd DIR --out DIR [--jobs N] [--long | HARNESS ...]

A harness is in verification/bounded and is part of its unit in a build with
cfg(kani) only. Kani checks every value of the inputs within the harness's
loop and size bounds. Native threads and assembly are outside this scope.
DIR of --vstd is the source of vstd at the pinned Verus commit; its macro removes the
contracts. Each wrong version in ROWS must fail.

ci.yml runs the default selection in parts: BOUNDED_PART=K/N takes every Nth harness,
from the Kth, with its wrong versions.
"""
import argparse
import collections
import concurrent.futures as futures
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "tools"))
import crates  # noqa: E402
from mutation_anchor import unique_anchor  # noqa: E402
VERSION = "0.69.0"
HARNESSES = {
    "accounts": "group_list empty_databases",
    "aio": "answers",
    "velc-alloc": "pool::keeps_blocks_apart pool::trims_only_an_idle_slab pool::production_row pool::drawer_limits allocator::resize_product",
    "avl": "repair_any_node insert_into_any_tree delete_from_any_tree",
    "cpuclock": "cpu_queries elapsed_seconds",
    "confquery": "string_setting kernel_page_size",
    "makeshim": "terminal_name login_name tty_name",
    "dirfd": "io::all io::third_descriptor io::is_terminal io::descriptor_mode io::process_break io::legacy_device io::directory_records io::symbolic_link_mode "
             "directory::metadata directory::closes_handle directory::sets_position",
    "ipc": "all semaphores file_key",
    "event": "all size word_io",
    "execpath": "all resource_limits",
    "filexfer": "all",
    "fsmeta": "all sync_all date_wrappers descriptor_owner",
    "fsstat": "native filesystem_view",
    "identity": "all",
    "inotify": "all",
    "intparse": "encode_l64",
    "linux": "linux::all linux::protect linux::unmap linux::mappings linux::control linux::polling linux::duplicate_closed_on_exec linux::owner linux::legacy_capacity locks::close_flags locks::stream_descriptor",
    "mb": "multibyte::read_character multibyte::write_character multibyte::read_utf16 multibyte::write_utf16 "
          "multibyte::initial_state multibyte::locale_ext::locale_answers multibyte::locale_ext::locale_lifetimes multibyte::locale_ext::duplicate_locale",
    "memadvice": "all advice",
    "net_unit": "all new_socket accept_with_flags",
    "netdb": "empty_databases",
    "velc-c": "thread_setters thread_getters word_attributes word_getters all signal_sets float_parts double_parts stdlib::seeds stdlib::numbers48 stdlib::numbers "
              "signal::group_signal signal::change_mask signal::legacy_mask signal::suspend signal::alt_stack error_slots",
    "posix": "all rename_with_flags adjusted_clock waiting delays alarms file_times link_target utc_base stat_compat",
    "posixmq": "all unlink_name",
    "postimer": "all callback::handle_operations",
    "process": "all",
    "procfd": "all priority_from_kernel wait_any",
    "quad": "compare negate from_double from_float to_double to_float from_integer to_integer add_special "
            "floor ceil trunc round modf rint nearbyint frexp to_long round_to_long next next_double next_float exponent "
            "exponent_as_number parts kind_and_sign largest_and_smallest",
    "velc-base": "buffer::grow_from_nothing buffer::grow_a_block buffer::shrink buffer::filled",
    "rt": "all closing second_descriptor write_at",
    "scan": "scanner::window scanner::decimal_field",
    "search": "queue_links linear_search table_of_any_keys table_grows",
    "sem": "initialize destroy observe_count",
    "spawn": "attributes actions::init_list actions::descriptor_actions",
    "stdio": "streams::stdio_ext::native_words streams::stdio_ext::buffer_config streams::stdio_ext::flush_all "
             "streams::stdio_ext::unread_window streams::stdio_ext::discard_windows streams::stdio_ext::set_error_bit "
             "streams::stdio_ext::positioning stream_lock::bounded_frame::status_entries",
    "strtod": "scaled::quarters",
    "sysadmin": "all secure time_setters",
    "temp": "random_bytes",
    "tmpfile": "file_or_directory memory_descriptor directory_descriptor",
    "termios": "all attributes speeds terminal_io pty_static_name pty_name_r",
    "thread_meta": "all constants thread_clock_id adjust_nice current_cpu",
    "thread_sync_extra": "spin",
    "thread_unit": "c11_sleep c11_yield reads_self cleanup_record",
    "vector": "all write_at with_flags timed_waits",
    "wait": "queue_keeps_the_order",
    "wctype": "locales byte_conversions",
    "xattr": "all",
}
# These need 2 to 20 minutes each and run only if they are named.
LONG = {"quad": "add_far add_apart add_near scale"}
# Started first: it alone takes a good part of a job.
SLOW = ("termios::pty_name_r",)
# This allowlist is also the proof map's source of x86-64 attribution.
X86 = {
    "accounts": HARNESSES["accounts"],
    "aio": "answers",
    "velc-alloc": HARNESSES["velc-alloc"],
    "avl": HARNESSES["avl"],
    "cpuclock": HARNESSES["cpuclock"],
    "confquery": HARNESSES["confquery"],
    "makeshim": HARNESSES["makeshim"],
    "dirfd": HARNESSES["dirfd"],
    "event": "all size fallbacks word_io",
    "execpath": HARNESSES["execpath"],
    "filexfer": "all",
    "fsmeta": HARNESSES["fsmeta"],
    "fsstat": HARNESSES["fsstat"],
    "identity": "all",
    "inotify": "all fallbacks",
    "intparse": HARNESSES["intparse"],
    "ipc": HARNESSES["ipc"],
    "linux": HARNESSES["linux"],
    "mb": HARNESSES["mb"],
    "memadvice": HARNESSES["memadvice"],
    "net_unit": HARNESSES["net_unit"],
    "netdb": HARNESSES["netdb"],
    "posix": HARNESSES["posix"],
    "posixmq": HARNESSES["posixmq"],
    "postimer": HARNESSES["postimer"],
    "process": "all",
    "procfd": HARNESSES["procfd"],
    "velc-c": HARNESSES["velc-c"],
    "velc-base": HARNESSES["velc-base"],
    "rt": HARNESSES["rt"],
    "scan": HARNESSES["scan"],
    "search": HARNESSES["search"],
    "sem": HARNESSES["sem"],
    "spawn": HARNESSES["spawn"],
    "stdio": HARNESSES["stdio"],
    "strtod": "scaled::quarters",
    "sysadmin": HARNESSES["sysadmin"],
    "termios": HARNESSES["termios"],
    "temp": HARNESSES["temp"],
    "tmpfile": HARNESSES["tmpfile"],
    "thread_meta": HARNESSES["thread_meta"],
    "thread_sync_extra": "spin",
    "thread_unit": HARNESSES["thread_unit"],
    "vector": HARNESSES["vector"],
    "wait": "queue_keeps_the_order",
    "wctype": HARNESSES["wctype"],
    "xattr": "all",
}


def native_harnesses(arch, long=False):
    if arch == "aarch64":
        return LONG if long else HARNESSES
    return X86 if arch == "x86_64" and not long else {}


def enabled(arch, unit, harness, long=False):
    return harness in native_harnesses(arch, long).get(unit, "").split()
# Exported functions that a harness checks with every value of their arguments and of what they
# read, and with every answer of the kernel: no assumption, size or loop leaves a value out. A row
# of `calls!` is one too. That there are no other cases is not taken from here: see `kinds`.
COMPLETE = {
    "accounts": {"empty_databases": "setspent endspent endutxent setutxent updwtmpx"},
    "aio": {"answers": "aio_error aio_return"},
    "cpuclock": {"cpu_queries": "clock_getcpuclockid", "elapsed_seconds": "difftime"},
    "confquery": {"string_setting": "confstr", "kernel_page_size": "getpagesize"},
    "makeshim": {"terminal_name": "ctermid", "login_name": "getlogin", "tty_name": "ttyname"},
    "dirfd": {"io::is_terminal": "isatty", "io::descriptor_mode": "fchmod", "io::process_break": "brk sbrk",
              "io::legacy_device": "__xmknod __xmknodat", "io::directory_records": "posix_getdents",
              "io::symbolic_link_mode": "lchmod", "directory::metadata": "dirfd telldir", "directory::closes_handle": "closedir"},
    "event": {"size": "epoll_create", "word_io": "eventfd_read eventfd_write"},
    "execpath": {"resource_limits": "getrlimit"},
    "fsmeta": {"sync_all": "sync", "date_wrappers": "futimens futimes lutimes utime utimes __futimesat", "descriptor_owner": "fchown"},
    "fsstat": {"native": "stat_native fstat_native", "filesystem_view": "statvfs fstatvfs"},
    "intparse": {"encode_l64": "l64a"},
    "ipc": {"file_key": "ftok"},
    "mb": {"multibyte::initial_state": "mbsinit",
           "multibyte::locale_ext::locale_answers": "localeconv __ctype_get_mb_cur_max",
           "multibyte::locale_ext::locale_lifetimes": "__uselocale freelocale",
           "multibyte::locale_ext::duplicate_locale": "__duplocale"},
    "linux": {"linux::unmap": "__munmap", "linux::protect": "__mprotect", "linux::mappings": "__mmap __velc_mremap",
              "linux::polling": "poll", "locks::close_flags": "posix_close", "locks::stream_descriptor": "isastream",
              "linux::legacy_capacity": "get_nprocs_conf get_nprocs get_phys_pages get_avphys_pages"},
    "netdb": {"empty_databases": "sethostent endhostent setservent endservent"},
    "velc-alloc": {"allocator::resize_product": "reallocarray"},
    "velc-c": {
        "float_parts": "crealf cimagf conjf cprojf", "double_parts": "creal cimag conj cproj",
        "stdlib::seeds": "srand48 seed48 lcong48", "stdlib::numbers": "rand_r",
        "stdlib::numbers48": "erand48 drand48 nrand48 lrand48 jrand48 mrand48",
        "signal_sets": "sigemptyset sigfillset sigaddset sigdelset sigismember sigorset sigandset sigisemptyset",
        "signal::group_signal": "killpg", "signal::change_mask": "sigprocmask pthread_sigmask",
        "signal::legacy_mask": "sighold sigrelse", "signal::suspend": "sigsuspend", "signal::alt_stack": "sigaltstack",
        "error_slots": "__errno_location __h_errno_location",
        "thread_setters": "pthread_attr_setdetachstate pthread_attr_setinheritsched pthread_attr_setschedpolicy "
                          "pthread_attr_setschedparam pthread_attr_setscope pthread_attr_setguardsize "
                          "pthread_attr_setstacksize pthread_attr_setstack",
        "thread_getters": "pthread_attr_getdetachstate pthread_attr_getinheritsched pthread_attr_getschedpolicy "
                          "pthread_attr_getschedparam pthread_attr_getscope pthread_attr_getguardsize "
                          "pthread_attr_getstacksize pthread_attr_getstack",
        "word_attributes": "pthread_mutexattr_settype pthread_mutexattr_setpshared pthread_condattr_setpshared "
                           "pthread_barrierattr_setpshared pthread_condattr_setclock pthread_mutexattr_init "
                           "pthread_condattr_init pthread_barrierattr_init",
        "word_getters": "pthread_mutexattr_gettype pthread_mutexattr_getrobust pthread_mutexattr_getprotocol "
                        "pthread_mutexattr_getpshared pthread_condattr_getclock pthread_condattr_getpshared "
                        "pthread_barrierattr_getpshared"},
    "posix": {"rename_with_flags": "renameat2", "adjusted_clock": "clock_adjtime", "delays": "sleep usleep", "alarms": "alarm",
              "link_target": "readlink readlinkat", "utc_base": "timespec_get",
              "stat_compat": "__xstat __lxstat __fxstat __fxstatat"},
    "posixmq": {"unlink_name": "mq_unlink"},
    "postimer": {"callback::handle_operations": "timer_gettime timer_settime timer_getoverrun timer_delete"},
    "procfd": {"wait_any": "wait3"},
    "quad": {"parts": "creall cimagl conjl cprojl"},
    "sem": {"initialize": "sem_init", "destroy": "sem_destroy", "observe_count": "sem_getvalue"},
    "spawn": {"attributes": "posix_spawnattr_init posix_spawnattr_destroy posix_spawnattr_setflags posix_spawnattr_getflags "
                            "posix_spawnattr_setpgroup posix_spawnattr_getpgroup posix_spawnattr_setsigdefault "
                            "posix_spawnattr_getsigdefault posix_spawnattr_setsigmask posix_spawnattr_getsigmask "
                            "posix_spawnattr_getschedpolicy posix_spawnattr_setschedpolicy "
                            "posix_spawnattr_getschedparam posix_spawnattr_setschedparam",
              "actions::init_list": "posix_spawn_file_actions_init",
              "actions::descriptor_actions": "posix_spawn_file_actions_addclose posix_spawn_file_actions_adddup2 posix_spawn_file_actions_addfchdir_np"},
    "stdio": {"streams::stdio_ext::native_words": "getw putw", "streams::stdio_ext::buffer_config": "setbuf setbuffer setlinebuf",
              "streams::stdio_ext::flush_all": "_flushlbf", "streams::stdio_ext::unread_window": "__freadptr",
              "streams::stdio_ext::discard_windows": "__fpurge", "streams::stdio_ext::set_error_bit": "__fseterr",
              "streams::stdio_ext::positioning": "fseek ftell fgetpos fsetpos"},
    "sysadmin": {"secure": "issetugid", "time_setters": "settimeofday stime"},
    "termios": {"attributes": "tcgetattr tcsetattr", "speeds": "cfsetospeed cfsetispeed cfsetspeed cfgetospeed cfgetispeed cfmakeraw",
                "terminal_io": "tcdrain tcsetpgrp unlockpt", "pty_name_r": "__ptsname_r", "pty_static_name": "ptsname"},
    "temp": {"random_bytes": "getrandom"},
    "tmpfile": {"directory_descriptor": "fchdir"},
    "thread_meta": {"thread_clock_id": "pthread_getcpuclockid", "adjust_nice": "nice", "current_cpu": "sched_getcpu",
                    "constants": "pthread_getconcurrency pthread_setconcurrency pthread_mutex_getprioceiling "
                                 "pthread_mutex_setprioceiling sched_getparam sched_getscheduler sched_setparam "
                                 "sched_setscheduler"},
    "thread_sync_extra": {"spin": "pthread_spin_init pthread_spin_destroy"},
    "thread_unit": {"c11_sleep": "thrd_sleep", "c11_yield": "thrd_yield",
                    "reads_self": "__velc_self", "cleanup_record": "_pthread_cleanup_push _pthread_cleanup_pop"},
    "vector": {"timed_waits": "ppoll pselect"},
    "wctype": {"byte_conversions": "btowc wctob"},
}
# Assumptions of these harnesses that leave out nothing for the functions of COMPLETE.
HARMLESS = {
    ("velc-c", "word_attributes"): "about the answer of the kernel, which only setrobust and setprotocol ask for",
    ("velc-c", "signal_sets"): "representative aligned placements of three sets and an arbitrary observed word",
    **{("velc-c", f"signal::{h}"): "the Linux status syscall returns zero or a negative errno"
       for h in ("group_signal", "change_mask", "legacy_mask", "alt_stack")},
    ("termios", "terminal_io"): "zero-or-error replies only for the two limited PID queries",
    ("termios", "pty_name_r"): "Linux TIOCGPTN returns zero with a nonnegative int PTY number or a negative errno",
    ("cpuclock", "elapsed_seconds"): "defined i64 subtraction in musl, with the existing native conversion assumption H4",
    ("mb", "multibyte::locale_ext::locale_lifetimes"): "all valid locale handle identities; an allocated handle being freed is not selected",
    ("velc-c", "stdlib::numbers48"): "what Verus proves of `advance48`",
    ("posix", "link_target"): "a native readlink result is a Linux error or an int byte count bounded by the requested capacity",
    ("posixmq", "unlink_name"): "Linux mq_unlink returns zero or a negative errno",
    ("postimer", "callback::handle_operations"): "live handles; zero or negative errno statuses, and any nonnegative overrun count",
    ("fsstat", "filesystem_view"): "the native statfs status is zero or a negative errno",
    ("tmpfile", "directory_descriptor"): "the acyclic native and procfd routes, with zero/error statuses and all nonnegative F_GETFD replies",
    ("dirfd", "io::descriptor_mode"): "acyclic native and procfd paths, zero/error statuses and all nonnegative F_GETFD replies",
    ("fsmeta", "descriptor_owner"): "acyclic native and procfd paths; F_GETFD on a negative descriptor cannot succeed",
    ("thread_unit", "c11_sleep"): "Linux nanosleep returns zero or a negative errno",
    ("thread_unit", "cleanup_record"): "a callable C cleanup pointer is non-null; all such address words are modeled",
    ("thread_meta", "current_cpu"): "Linux getcpu returns zero or a negative errno",
    **{("stdio", f"streams::stdio_ext::{h}"): "well-formed native cursor address image; no buffer bytes are accessed"
       for h in ("unread_window", "discard_windows", "set_error_bit")},
    ("stdio", "streams::stdio_ext::positioning"): "valid C FILE images and caller position storage; seek and tell are distinct delegates",
    ("thread_sync_extra", "spin"): "about trylock and lock only",
}
SHORT = "the kernel answers an int or an error, and at most four calls"
BEHIND = "the function behind the entry, not the entry itself"
# Exported functions that harnesses check with a limit, and the limit.
LIMITED = {
    "dirfd": {"__dup3": f"different descriptors; {SHORT}",
              **dict.fromkeys(("rewinddir", "seekdir"), "one repositioning call with an uncontended directory lock")},
    "cpuclock": {"clock": "direct Linux process CPU clock syscall with normalized time; no vDSO route"},
    "execpath": {"setrlimit": "single thread; no process-wide coordination on legacy fallback"},
    "ipc": {"semget": SHORT},
    "linux": {"__velc_fcntl": SHORT},
    "mb": {"mbrtowc": "explicit state only; at most five bytes and the states that the start of a character leaves",
           "mbrtoc16": "explicit state only; at most five bytes and the states that the start of a character leaves",
           "wcrtomb": "non-null destination; `ps` passed as NULL (ignored by the implementation)", "c16rtomb": "explicit state only; the states that a call leaves"},
    "memadvice": {n: "the kernel answers zero or an error" for n in ("posix_madvise", "mlock2")},
    "net_unit": {n: SHORT for n in ("socket", "accept4")},
    "velc-c": {"rand": "serial draws after reseeding, with at most one transition to threaded mode",
               "srand": "one reseed from the initial state before thread creation",
               **dict.fromkeys(("pthread_mutexattr_setrobust", "pthread_mutexattr_setprotocol"),
                               "the kernel answers zero or an error; one call in one thread")},
    "posix": {**{n: SHORT for n in ("__clock_nanosleep", "nanosleep", "utimensat")},
              "ualarm": "setitimer succeeds; musl may read an uninitialized old timer on failure"},
    "procfd": {"getpriority": "the kernel answers 1 to 40 or an error"},
    "quad": {**{n: BEHIND for n in "floorl ceill truncl modfl roundl rintl nearbyintl frexpl ilogbl scalbnl ldexpl nextafterl "
                "nexttowardl logbl nexttoward nexttowardf fmaxl fminl copysignl fabsl __fpclassifyl __signbitl".split()},
             **{n: f"no NaN; {BEHIND}" for n in ("lrintl", "llrintl", "llroundl")}, "lroundl": "no NaN", "nanl": "a null pointer"},
    "rt": {"close": f"{SHORT}; AIO close hook modeled as descriptor identity", "dup2": SHORT, "pwrite": SHORT},
    "stdio": dict.fromkeys(
        "feof feof_unlocked _IO_feof_unlocked ferror ferror_unlocked _IO_ferror_unlocked "
        "clearerr clearerr_unlocked fileno fileno_unlocked".split(),
        "serialized raw, elided, uncontended and recursively owned cases with a modeled current TID; no waiting path"),
    "termios": dict.fromkeys(("tcgetpgrp", "tcgetsid"), "the ioctl answers zero or a Linux error; its private output word is modeled"),
    "tmpfile": {"remove": SHORT},
    "vector": {n: SHORT for n in ("pwritev", "preadv2", "pwritev2")},
    "wctype": {f"__isw{n}_l": "the same as without a locale; only a test compares that with musl"
               for n in "alnum alpha blank cntrl digit graph lower print punct space upper xdigit".split()},
}
# Native paths with a different domain than the corresponding Arm harness.
X86_LIMITED = {
    "dirfd": {"io::third_descriptor": {"__dup3": SHORT}},
    "event": {"size": {"epoll_create": SHORT},
              "fallbacks": dict.fromkeys("epoll_create1 epoll_pwait epoll_wait eventfd signalfd".split(), SHORT)},
    "inotify": {"fallbacks": dict.fromkeys(("inotify_init", "inotify_init1"), SHORT)},
    "termios": {"attributes": {"tcgetattr": "the kernel answers zero or an error"}},
    "thread_meta": {"current_cpu": {"sched_getcpu": "direct getcpu syscall only; musl's x86-64 vDSO route is not modeled"}},
}
# Each control names the failed property: (harness file stem, assertion text).
# A dict in the last column selects distinct properties on the two CPUs.
NUMBER = ("calls", "CALLS[0][0] == number")
REGISTER = ("calls", "CALLS[0][at + 1] == registers[at]")
POINT = ("calls", "POINTS == if kind.as_bytes()[1] == b'o' || kind.len() == 12 { 1 } else { 0 }")
STEP = ("calls", "CALLS[self.at][0] == number")
WORD = ("calls", "CALLS[self.at][i + 1] == words[i]")
RESULT = ("calls", "statement(&mut m) == result")
TRACE = ("calls", "m.at == COUNT")
# Unit, file, right, wrong, harness, expected assertion.
ROWS = [
    ("aio", "standalone.rs", "visible_status(field.load(Acquire))", "field.load(Acquire)", "answers", ("aio", "aio_error(cb, Tracked::assume_new()) as u32 == old[28] & 0x7fff_ffff")),
    ("velc-alloc", "pool.rs", "self.base = ptr::null_mut();\n        }", "}", "pool::trims_only_an_idle_slab", ("alloc", "len == SLAB && base == MAPPED && !base.is_null()")),
    ("velc-alloc", "pool.rs", "base.with_addr(base.addr() + place.data)", "base.with_addr(base.addr() + place.data + 16)",
     "pool::keeps_blocks_apart", ("alloc", "header.base.cast_const().cast() == ptr::from_ref(class)")),
    ("velc-alloc", "pool_logic.rs", "self.recycled = last;", "", "pool::keeps_blocks_apart", ("alloc", "data.addr().abs_diff(other.addr()) == CAPACITY + SLOT_OFFSET")),
    ("velc-alloc", "pool.rs", "let layout = &layouts[index];\n        let Ok", "let layout = &layouts[index + 1];\n        let Ok", "pool::production_row", ("alloc", "allocator production slot spacing")),
    ("velc-alloc", "pool_logic.rs", "3=>32,_=>4", "3=>32,_=>5", "pool::drawer_limits", ("alloc", "allocator drawer depth")),
    ("velc-alloc", "pool_logic.rs", "\n if depth>=8 && step<8 {(lane+step)%8}", "\n if depth>=8 && step<8 {lane}", "pool::drawer_limits", ("alloc", "x < depth && (a == b || x != y)")),
    ("avl", "standalone.rs", "set_child(y, o, tree::child(z, d,", "set_child(y, o, tree::child(z, o,", "repair_any_node", ("avl", "found[at] == n")),
    ("avl", "standalone.rs", "nr != prior", "nr > prior", "repair_any_node", ("avl", "changed == ((*root).height != prior)")),
    ("avl", "standalone.rs", "(parent, changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree)), ", "(parent, changed, ", "delete_from_any_tree", ("avl", "(*x).height == 1 + l.max(r)")),
    ("velc-c", "../../velc-math/src/complex.rs", "decode_binary32(flip32(encode_binary32(a.im)))", "a.im", "float_parts", ("velc-c", "bits(conjf(z)) == (x.to_bits(), (-y).to_bits())")),
    ("dirfd", "io.rs", "ret(raw(109, pid as usize, pgid as usize, 0, 0))", "ret(raw(109, pgid as usize, pid as usize, 0, 0))",
     "io::all", REGISTER),
    ("event", "standalone.rs", "if valid_size(n)", "if n >= 0", "size", {"aarch64": ("event", "r == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 22 }"), "x86_64": RESULT}),
    ("filexfer", "standalone.rs", "alloc_args(fd, 0, b, n), true", "alloc_args(fd, 0, b, n), false", "all", ("filexfer", "result == want as _")),
    ("fsstat", "standalone.rs", "unsafe { out.write(ZERO) };\n    ret(raw(138", "ret(raw(138", "native", ("fsstat", "words.add(at).read() == 0 && words.addr() == b")),
    ("ipc", "standalone.rs", "ret(raw(67, p as usize", "ret(raw(68, p as usize", "all", NUMBER),
    ("linux", "linux.rs", "let check = checks::mmap_validate(n, off);", "let check = checks::mmap_validate(n, 0);", "linux::mappings", ("linux", "r.addr() == usize::MAX && calls::ERRNO == e && calls::COUNT == 0")),
    ("linux", "checks.rs", "let last = addr.wrapping_add(n).wrapping_add(page - 1);", "let last = addr.wrapping_add(n).wrapping_add(page);",
     "linux::protect", REGISTER),
    ("linux", "linux.rs", "ret(point(7, fds as usize, n, timeout as usize", "ret(point(7, fds as usize, n, timeout.max(0) as usize", "linux::polling", {"aarch64": ("linux", "unsafe { TIME } == if time < 0 { None } else { Some((long / 1000, long % 1000 * 1_000_000)) }"), "x86_64": REGISTER}),
    ("linux", "linux.rs", "if cmd == F_SETLKW {", "if cmd == F_SETLKW - 1 {", "linux::control", POINT),
    ("mb", "lib.rs", "*word=pack(p);", "*word=pack(Pending{class:0,..p});", "multibyte::read_character", ("mb", "state.word == word && errno == unsafe { ERROR }")),
    ("mb", "lib.rs", "*word=0;\n    (i,p.v)", "(i,p.v)", "multibyte::read_character", ("mb", "state.word == word && errno == unsafe { ERROR }")),
    ("mb", "uchar.rs", "*w=lo;", "", "multibyte::read_utf16", ("mb", "r == expected && state.word == word && errno == unsafe { ERROR }")),
    ("net_unit", "sockets.rs", "accept = point 43", "accept = raw 43", "all", POINT),
    ("velc-c", "pthread.rs", "    ptr_mut_write(size, Tracked(p), value);\n    result\n", "    result\n", "thread_getters", ("velc-c", "pthread_attr_getstacksize(&*a, &mut size, Tracked::assume_new()) == 0 && size == word(0)")),
    ("velc-c", "pthread.rs", "set_int_attr(a, IntAttr::Detach, n)", "set_int_attr(a, IntAttr::Inherit, n)",
     "thread_setters", ("velc-c", "r == want && new[at] == expected[at]")),
    ("velc-c", "pthread.rs", "update_word(a, WordAttr::Kind, n, 0)", "update_word(a, WordAttr::Kind, n & 1, 0)",
     "word_attributes", ("velc-c", "r == want && a == if want == 0 { new } else { old }")),
    ("posix", "posix.rs", "(old_fd, old, new_fd, new);", "(new_fd, old, old_fd, new);", "all", REGISTER),
    ("posixmq", "standalone.rs", "mq_timedsend(fd, msg, len, prio, core::ptr::null())", "mq_timedsend(fd, msg, len, 0, core::ptr::null())", "all", REGISTER),
    ("process", "standalone.rs", "ret(raw(\n        61,\n        pid_arg(pid) as usize,\n        status as usize,\n        options as usize,\n        usage as usize,\n        0,\n    ))",
     "ret(point(\n        61,\n        pid_arg(pid) as usize,\n        status as usize,\n        options as usize,\n        usage as usize,\n        0,\n        0,\n    ))",
     "all", POINT),
    ("quad", "basic.rs", "rest == half && odd,", "rest == half && !odd,", "rint", ("quad", "r.0 == want")),
    ("quad", "basic.rs", "current(x, 0)", "current(x, INEXACT)", "nearbyint", ("quad", "unsafe { FLAGS } == flags")),
    ("quad", "basic.rs", "integral(x, INEXACT, |_, _, _| x.sign())", "integral(x, INEXACT, |_, _, _| !x.sign())", "floor", ("quad", "r.0 == want")),
    ("quad", "basic.rs", "|rest, half, _| rest >= half", "|rest, half, _| rest > half", "round", ("quad", "r.0 == want")),
    ("quad", "basic.rs", "let shift = rest.leading_zeros() - 15;", "let shift = rest.leading_zeros() - 14;", "modf", ("quad", "part.frac() | 1 << 112 == rest << shift && rest << shift >> shift == rest")),
    ("quad", "basic.rs", "0 if x == Q::ZERO => (x, Some(0)),", "0 if x == Q::ZERO => (x, None),", "frexp", ("quad", "part.0 == x.0 && e == if x.is_zero() { Some(0) } else { None }")),
    ("quad", "basic.rs", "return x + x;\n    }\n    if r.exp() == 0 {", "return r;\n    }\n    if r.exp() == 0 {", "next", ("quad", "r.0 == if stays { x.0 } else { INFINITY | x.0 & SIGN }")),
    ("quad", "basic.rs", "u64::from(y.sign()) << 63 | 1", "u64::from(wide.sign()) << 63 | 1", "next_double", ("quad", "r.to_bits() == want.to_bits()")),
    ("quad", "basic.rs", "u32::from(y.sign()) << 31 | 1", "1", "next_float", ("quad", "r.to_bits() == want.to_bits()")),
    ("quad", "basic.rs", "return if x.sign() { y } else { x };", "return x;", "largest_and_smallest", ("quad", "key(high) == key(x).max(key(y)) && key(low) == key(x).min(key(y))")),
    ("quad", "basic.rs", "return -Q::INFINITY;", "return Q::INFINITY;", "exponent_as_number", ("quad", "r.0 == INFINITY | SIGN && unsafe { FLAGS } == soft::DIVBYZERO")),
    ("quad", "soft.rs", "BIAS + 62 - shift as i32", "BIAS + 63 - shift as i32", "from_integer", ("quad", "same(Q::from_u64(n), n as f128)")),
    ("quad", "soft.rs", "negative && whole == limit", "negative && whole > limit", "to_integer", ("quad", "a.to_i64() == x as i64")),
    ("quad", "soft.rs", "x.is_infinite() && y.is_infinite() && x.0 != y.0", "x.is_infinite() && y.is_infinite() && x.0 == y.0",
     "add_special", ("quad", "same(a + b, x + y)")),
    ("quad", "soft.rs", "round_pack(self.sign(), e - BIAS + bias, m", "round_pack(self.sign(), e - BIAS + bias + 1, m", "to_double", ("quad", "r.to_bits() == s.to_bits() || r.is_nan() && s.is_nan()")),
    ("quad", "soft.rs", "if v.sign() { -magnitude }", "if v.sign() { magnitude }", "compare", ("quad", "a.partial_cmp(&b) == x.partial_cmp(&y)")),
    ("velc-base", "buffer.rs", "if need <= self.cap {", "if need <= self.cap + 1 {", "buffer::grow_a_block", ("buffer", "buf.len() == len && len <= buf.cap")),
    ("velc-base", "block.rs", "new * size_of::<T>()", "new", "buffer::grow_from_nothing", ("buffer", "size == if old.is_null() { 36 } else { 64 }")),
    ("velc-base", "buffer.rs", "if self.cap != 0 {", "if self.len != 0 {", "buffer::shrink", ("buffer", "unsafe { LIVE } == 0")),
    ("velc-base", "block.rs", "let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };\n    *data = moved;\n    *cap = new;",
     "*cap = new;\n    let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };\n    *data = moved;", "buffer::grow_a_block", ("buffer", "buf.cap == cap")),
    ("search", "standalone.rs", "ptr_mut_ref(next, Tracked(nodes.tracked_borrow_mut(next))).prev = item;", "", "queue_links", ("search", "(*at(k)).next == next && (*at(k)).prev == prev")),
    ("search", "table.rs", "enter(Ghost(to), Ghost(new), at, e, Ghost(x.text), Ghost(n), Ghost(i), Tracked(&mut *slots));", "", "table_grows", ("search", "found == (i < 6 || i == 6 && grown)")),
    ("search", "standalone.rs", "n.write(count + 1);", "", "linear_search", ("search", "n == old + usize::from(place.is_none())")),
    ("spawn", "standalone.rs", "a.pgroup = g", "a.flags = g", "attributes", ("spawn", "o.0[at] == want[at]")),
    ("sysadmin", "standalone.rs", "umount2 = Umount -> i32, (dir: *const c_char, flags: i32), [dir.expose_provenance(), word(flags)]",
     "umount2 = Umount -> i32, (dir: *const c_char, flags: i32), [dir.expose_provenance(), flags as u32 as usize]", "all", REGISTER),
    ("termios", "standalone.rs", "Tracked(cc), [0, 1]", "Tracked(cc), [0, 0]", "speeds", ("termios", "a.line == b.line && a.chars[at] == b.chars[at] && a.ispeed == b.ispeed && a.ospeed == b.ospeed")),
    ("termios", "standalone.rs", "set_speed(p, s, 0)", "set_speed(p, s, 1)", "speeds", ("termios", "a.input == b.input && a.output == b.output && a.control == b.control && a.local == b.local")),
    ("termios", "standalone.rs", "return fail(22);\n    };\n    unsafe { c.write(next) };", "return -1;\n    };\n    unsafe { c.write(next) };", "speeds", ("termios", "r == -1 && errno == 22")),
    ("vector", "vector.rs", "readv=19;writev=20;", "readv=20;writev=19;", "all", NUMBER),
    ("vector", "vector.rs", "ret(raw(\n        20,", "ret(point(\n        20,", "all", POINT),
    ("scan", "lib.rs", "self.used -= 1;", "self.used = 0;", "scanner::window", ("scan", "scanner unread restores the cursor")),
    ("scan", "item.rs", "self.source.consume(i);", "self.source.consume(i - 1);", "scanner::decimal_field", ("scan", "decimal field leaves its delimiter unread")),
    ("wait", "queue.rs", "Links { prev: last, next", "Links { prev: core::ptr::null_mut(), next", "queue_keeps_the_order", ("wait", "(*at(k)).prev == if k == 0 { ptr::null_mut() } else { at(k - 1) }")),
    ("wait", "queue.rs", "set_prev(next, prev,", "set_prev(next, node,", "queue_keeps_the_order", ("wait", "(*at(k)).prev == if k == 0 { ptr::null_mut() } else { at(k - 1) }")),
    ("xattr", "standalone.rs", "Address::NoFollow=>1,", "Address::NoFollow=>2,", "all", NUMBER),
    ("velc-c", "../../velc-os/src/rng.rs", "STATE.store(next, Ordering::Relaxed);", "", "stdlib::numbers", ("rng", "rand() == (ANSWER >> 33) as i32 && ASKED.0 == state")),
    ("velc-c", "../../velc-os/src/rng.rs", "compare_exchange_weak(state, next,", "compare_exchange_weak(state, state,", "stdlib::numbers", ("rng", "rand stores the preceding draw")),
    ("velc-c", "../../velc-os/src/rng.rs", "x / 0x10000;", "x / 0x20000;", "stdlib::numbers48", ("rng", "rand48 projects the advanced state")),
    ("velc-c", "../../velc-os/src/rng.rs", "old.write(g.read());", "", "stdlib::seeds", ("rng", "number(a) == number(b)")),
    ("rt", "lib.rs", "if failed(flags) || flags & 0x400 != 0", "if failed(flags)", "write_at", TRACE),
    ("rt", "lib.rs", "if offset == -1 { -2 } else { offset }", "offset", "write_at", WORD),
    ("rt", "lib.rs", "while r == 0usize.wrapping_sub(EBUSY)", "while r == 0usize.wrapping_sub(EINVAL)", "second_descriptor", {"aarch64": TRACE, "x86_64": RESULT}),
    ("net_unit", "sockets.rs", "if !checks::only_flags(flags) {\n        return errno(checks::EINVAL) as c_int;\n    }", "", "accept_with_flags", TRACE),
    ("tmpfile", "standalone.rs", "raw(84, p as usize, 0, 0)", "raw(87, p as usize, 0, 0)", "file_or_directory", {"aarch64": WORD, "x86_64": STEP}),
    ("procfd", "standalone.rs", "if r < 0 { r } else { priority(r) }", "priority(r)", "priority_from_kernel", RESULT),
    ("strtod", "scaled.rs", "let carried = kept >> bits;", "let carried = 0u128;", "scaled::quarters", ("strtod", "rounding reports the carry")),
    ("vector", "vector.rs", "Dispatch::Position => ret(positional(296, fd, iov, count, offset, 0))",
     "Dispatch::Position => unsafe { pwritev(fd, iov, count, offset) }", "with_flags", STEP),
    ("velc-c", "../../velc-thread/src/attributes.rs",
     "raw(274, 0, &raw mut head as usize, &raw mut len as usize, 0)",
     "raw(274, 0, &raw mut len as usize, &raw mut head as usize, 0)",
     "word_attributes", ("velc-c", "mutex probe native number and operands")),
    ("velc-c", "../../velc-thread/src/attributes.rs", "raw(202, &raw mut local as usize, 6, 0, 0)",
     "raw(202, &raw mut local as usize, 7, 0, 0)",
     "word_attributes", ("velc-c", "mutex probe native number and operands")),
    ("velc-c", "../../velc-thread/src/attributes.rs", "raw(202, &raw mut local as usize, 6, 0, 0)",
     "0", "word_attributes", ("velc-c", "mutex probe call count")),
    ("velc-c", "pthread.rs", "ptr_mut_write(addr, Tracked(pa), stack);\n    }\n    status",
     "ptr_mut_write(addr, Tracked(pa), stack);\n    } else { ptr_mut_write(size, Tracked(ps), 77); }\n    status",
     "thread_getters", ("velc-c", "getstack error preserves both outputs")),
    ("rt", "lib.rs", "let fd = unsafe { __velc_aio_close(fd) };", "let fd = fd;",
     "closing", ("rt", "AIO close receives the descriptor")),
    ("velc-c", "../../velc-os/src/rng.rs", "unsafe { seed48(words.as_ptr()) };",
     "unsafe { global48().cast::<[u16; 3]>().write(words) };",
     "stdlib::seeds", ("rng", "srand48 saves the preceding seed")),
    ("velc-c", "../../velc-os/src/rng.rs", "[0, 0, 0, 0xe66d, 0xdeec, 5, 11]",
     "[0, 0, 0, 0xe66d, 0xdeec, 5, 0]", "stdlib::seeds", ("rng", "first seed48 uses musl's initial image")),
    ("velc-c", "../../velc-os/src/rng.rs", "[0, 0, 0, 0xe66d, 0xdeec, 5, 11]",
     "[0, 0, 0, 0xe66d, 0xdeec, 5, 0]", "stdlib::numbers48", ("rng", "first rand48 draw uses musl's initial image")),
    ("velc-c", "../../velc-thread/src/mask.rs", "unsafe { write_word(set, app_signals()) };",
     "unsafe { write_word(set, u64::MAX) };", "signal_sets", ("velc-c", "sigset low word")),
    ("velc-c", "../../velc-thread/src/mask.rs", "if status_signal(sig) {",
     "if mutable_signal(sig) {", "signal_sets", ("velc-c", "sigset result and errno")),
    ("velc-c", "../../velc-thread/src/mask.rs", "unsafe { write_word(set, empty_word()) };",
     "unsafe { write_word(set, empty_word()); set.cast::<u64>().add(1).write(0); };",
     "signal_sets", ("velc-c", "sigset preserves other words")),
    ("dirfd", "io.rs", "r.wrapping_add(1)\n}", "r\n}",
     "io::is_terminal", ("dirfd", "isatty maps ioctl result")),
    ("termios", "standalone.rs", "ret(point(16, fd as usize, 0x5409, 1, 0, 0, 0))",
     "ret(point(16, fd as usize, 0x5409, 0, 0, 0, 0))", "terminal_io", REGISTER),
    ("termios", "standalone.rs", "get_ioc(fd, 0x80045430)", "get_ioc(fd, 0x540f)",
     "pty_name_r", ("termios", "ptsname_r queries the PTY number")),
    ("termios", "standalone.rs", "let (n, e) = name_copy(cap, len);",
     "let (n, e) = name_copy(cap.saturating_sub(1), len);", "pty_name_r",
     ("termios", "ptsname_r writes the bounded name prefix and leaves the caller frame intact")),
    ("termios", "standalone.rs", "__ptsname_r(fd, p, 22)", "__ptsname_r(fd, p, 21)",
     "pty_static_name", ("termios", "ptsname offers the full static name room")),
    ("termios", "standalone.rs", "let key = 0i32;", "let key = 1i32;",
     "terminal_io", ("termios", "terminal ioctl input word")),
    ("termios", "standalone.rs", "get_ioc(fd, 0x5429).unwrap_or_else(fail)",
     "get_ioc(fd, 0x540f).unwrap_or_else(fail)", "terminal_io", REGISTER),
    ("posix", "posix.rs", "ret(sys4(229, clock as usize, out as usize, 0, 0)) as c_int",
     "ret(sys4(229, 0, out as usize, 0, 0)) as c_int", "all", REGISTER),
    ("event", "standalone.rs", "read(fd, out.cast(), 8)", "read(fd, out.cast(), 7)",
     "word_io", ("event", "eventfd read operands")),
    ("event", "standalone.rs", "word_status(unsafe { write(fd, (&raw const value).cast(), 8) })",
     "let wrong = value ^ 1; word_status(unsafe { write(fd, (&raw const wrong).cast(), 8) })",
     "word_io", ("event", "eventfd write operands")),
    ("procfd", "standalone.rs", "wait4(-1, status, options, usage)", "wait4(0, status, options, usage)",
     "wait_any", ("procfd", "wait3 native wait4 operands")),
    ("fsmeta", "fsmeta.rs", "raw(checks::flush_number(Writeback::Global), 0, 0, 0, 0, 0)",
     "raw(checks::flush_number(Writeback::Descriptor), 0, 0, 0, 0, 0)", "sync_all", NUMBER),
    ("sysadmin", "standalone.rs", "sub: nsec,", "sub: nsec + 1,",
     "time_setters", ("sysadmin", "time setter forwards realtime and timespec")),
    ("thread_meta", "standalone.rs", "ptr_mut_write(out, Tracked(p), thread_cpu_clock(tid));",
     "ptr_mut_write(out, Tracked(p), thread_cpu_clock(tid.wrapping_add(1)));",
     "thread_clock_id", ("thread_meta", "pthread CPU clock ID uses native TID")),
    ("thread_meta", "nice.rs", "let base = if need_base(inc) {", "let base = if !need_base(inc) {",
     "adjust_nice", ("thread_meta", "nice query and set arguments")),
    ("thread_meta", "nice.rs", "if unsafe { setpriority(PRIO_PROCESS, 0, requested) } == 0 {\n        requested",
     "if unsafe { setpriority(PRIO_PROCESS, 0, requested) } == 0 {\n        unsafe { __errno_location().write(0) };\n        requested",
     "adjust_nice", ("thread_meta", "nice preserves errno after successful setpriority")),
    ("thread_meta", "nice.rs", "let requested = plan_priority(inc, base);",
     "let requested = plan_priority(inc, base);\n    unsafe { __errno_location().write(0) };",
     "adjust_nice", ("thread_meta", "nice preserves errno at setpriority entry")),
    ("cpuclock", "standalone.rs", "cpu_error(raw_error(syscall(229, id, &mut t)))",
     "cpu_error(raw_error(syscall(228, id, &mut t)))",
     "cpu_queries", ("cpuclock", "CPU clock ID queries native clock_getres")),
    ("cpuclock", "standalone.rs", "raw_error(syscall(228, 2, &mut t))",
     "raw_error(syscall(228, 3, &mut t))", "cpu_queries", ("cpuclock", "clock selects the process CPU time clock")),
    ("makeshim", "standalone.rs", "[47,100,101,118,47,116,116,121,0]",
     "[47,100,101,118,47,116,116,122,0]", "terminal_name", ("makeshim", "ctermid static path on first use")),
    ("posix", "posix.rs", "let (sec, nsec) = checks::subsecond(micros);",
     "let (sec, nsec) = checks::subsecond(micros.wrapping_add(1));",
     "delays", ("posix", "delay request and remainder alias")),
    ("posix", "posix.rs", "sec: sec as i64,\n                usec: 0,",
     "sec: 0,\n                usec: 0,", "alarms", ("posix", "alarm installs the requested timer")),
    ("execpath", "standalone.rs", "raw(302, 0, resource as usize, 0, old as usize)",
     "raw(302, 1, resource as usize, 0, old as usize)", "resource_limits", ("execpath", "resource limit native request")),
    ("execpath", "standalone.rs", "unsafe { old.write(temp.assume_init()) };",
     "unsafe { let got = temp.assume_init(); old.write(Rlimit { cur: got.max, max: got.cur }); };",
     "resource_limits", ("execpath", "resource limit result, frame and errno")),
    ("makeshim", "standalone.rs", r'*b"LOGNAME\0"', r'*b"GOGNAME\0"',
     "login_name", ("makeshim", "getlogin asks for LOGNAME")),
    ("makeshim", "standalone.rs", "static mut TTY: [c_char; 32] = [0; 32];",
     "static mut TTY: [c_char; 32] = [1; 32];", "tty_name", ("makeshim", "ttyname buffer before its call")),
    ("makeshim", "standalone.rs", "ttyname_r(fd, p, 32)", "ttyname_r(fd, p, 31)",
     "tty_name", ("makeshim", "ttyname descriptor, extent and stable buffer")),
    ("fsmeta", "checks.rs", "flags:AT_SYMLINK_NOFOLLOW,use_path:true", "flags:0,use_path:true",
     "date_wrappers", ("fsmeta", "timestamp wrapper routing operands")),
    ("fsmeta", "checks.rs", "Timespec{sec:t.mtime,nsec:0}", "Timespec{sec:t.atime,nsec:0}",
     "date_wrappers", ("fsmeta", "timestamp wrapper forwards both timespecs")),
    ("accounts", "standalone.rs", "fn getgroups(n: i32, out: *mut u32) -> i32 {", "fn getgroups(n: i32, out: *mut u32) -> i32 {\n    let n = n ^ 1;", "group_list", REGISTER),
    ("temp", "tempfile.rs", "buf.expose_provenance(),\n            n,\n            flags as usize,", "buf.expose_provenance(),\n            n,\n            (flags ^ 1) as usize,", "random_bytes", REGISTER),
    ("tmpfile", "standalone.rs", "ret(raw(319, name as usize, flags as usize, 0))", "ret(raw(319, name as usize, 0, 0))", "memory_descriptor", REGISTER),
    ("posix", "posix.rs", "let size = checks::readlink_len(n);", "let size = n;", "link_target", ("posix", "readlink forwards the path and effective capacity")),
    ("posix", "posix.rs", "let out = if n == 0 { &raw mut dummy } else { out };", "let out = if n == 0 && out.is_null() { &raw mut dummy } else { out };", "link_target", ("posix", "readlink isolates the caller from the private scratch write")),
    ("posix", "posix.rs", "unsafe { __clock_gettime(checks::CLOCK_REALTIME, out) }", "unsafe { __clock_gettime(1, out) }", "utc_base", ("posix", "timespec_get requests realtime only for TIME_UTC")),
    ("thread_meta", "standalone.rs", "[(&raw mut cpu).expose_provenance(), 0, 0, 0, 0, 0]", "[(&raw mut cpu).expose_provenance(), 1, 0, 0, 0, 0]", "current_cpu", ("thread_meta", "getcpu requests only the CPU index")),
    ("vector", "checks.rs", "pub const KERNEL_SIGSET_SIZE:usize=8;", "pub const KERNEL_SIGSET_SIZE:usize=16;", "timed_waits", ("vector", "timed wait passes the native signal mask and size")),
    ("dirfd", "directory.rs", "    state::descriptor(d)\n", "    d.tell as c_int\n", "directory::metadata", ("directory", "directory accessors return the cached descriptor and position")),
    ("dirfd", "directory.rs", "Some(fd) => unsafe { close(fd.fd) },", "Some(fd) => unsafe { close(fd.fd ^ 1) },", "directory::closes_handle", ("directory", "closedir closes the descriptor and frees the handle")),
    ("dirfd", "directory.rs", "state::descriptor(meta), plan.offset, plan.whence", "state::descriptor(meta), plan.offset, plan.whence + 1", "directory::sets_position", ("directory", "directory repositioning uses SEEK_SET")),
    ("accounts", "utmp.rs", "fn endutxent() {}", "fn endutxent() { crate::set_errno(7); }", "empty_databases", ("accounts", "empty account database entries preserve errno")),
    ("netdb", "reference_empty.rs", "fn sethostent(_stay: i32) {}", "fn sethostent(_stay: i32) { crate::set_errno(7); }", "empty_databases", ("netdb", "empty network database entries preserve errno")),
    ("linux", "locks.rs", "    unsafe { close(fd) }\n}", "    unsafe { close(fd ^ 1) }\n}", "locks::close_flags", ("locks", "posix_close forwards only the descriptor to close")),
    ("stdio", "streams.rs", "fread((&raw mut value).cast(), size_of::<c_int>(), 1, stream)",
     "fread((&raw mut value).cast(), 1, 1, stream)", "streams::stdio_ext::native_words", ("stdio", "stdio native words forward one int and the stream")),
    ("stdio", "streams.rs", "fread((&raw mut value).cast(), size_of::<c_int>(), 1, stream) } != 0 {",
     "fread((&raw mut value).cast(), size_of::<c_int>(), 1, stream) } != 0 || value != 0 {",
     "streams::stdio_ext::native_words", ("stdio", "getw returns EOF for a short item")),
    ("stdio", "streams.rs", "fwrite((&raw const value).cast(), size_of::<c_int>(), 1, stream)",
     "fwrite((&raw const value).cast(), 1, 1, stream)", "streams::stdio_ext::native_words", ("stdio", "stdio native words forward one int and the stream")),
    ("stdio", "stdio_ext.rs", "if buf.addr() == 0 { 2 } else { 0 }", "if buf.addr() != 0 { 2 } else { 0 }",
     "streams::stdio_ext::buffer_config", ("stdio", "stdio buffer helpers forward the native mode and extent")),
    ("stdio", "stdio_ext.rs", "setvbuf(p, ptr::null_mut(), 1, 0,", "setvbuf(p, ptr::null_mut(), 0, 0,",
     "streams::stdio_ext::buffer_config", ("stdio", "stdio buffer helpers forward the native mode and extent")),
    ("stdio", "stdio_ext.rs", "unsafe { setvbuf(p, ptr::null_mut(), 1, 0, Tracked(flags), Tracked(line), Tracked(buffer)) };",
     "unsafe { setvbuf(p, ptr::null_mut(), 1, 0, Tracked(flags), Tracked(line), Tracked(buffer)) };\n    unsafe { __errno_location().write(0) };",
     "streams::stdio_ext::buffer_config", ("stdio", "stdio buffer helpers preserve errno")),
    ("stdio", "stdio_ext.rs", "unsafe { fflush(ptr::null()) };", "unsafe { fflush((&raw const OUTPUT).cast()) };",
     "streams::stdio_ext::flush_all", ("stdio", "_flushlbf forwards NULL to fflush")),
    ("stdio", "stdio_ext.rs", "ptr_mut_write(out_size, Tracked(slot.tracked_borrow_mut()), n)",
      "ptr_mut_write(out_size, Tracked(slot.tracked_borrow_mut()), 0)",
     "streams::stdio_ext::unread_window", ("stdio", "__freadptr returns exactly the unread window")),
    ("stdio", "streams.rs", "unsafe { __fseeko(stream, off, whence) }",
     "unsafe { __fseeko(stream, off, whence ^ 1) }", "streams::stdio_ext::positioning",
     ("stdio", "stdio positioning forwards the requested offset and origin")),
    ("stdio", "streams.rs", "unsafe { __fseeko(stream, pos.read(), 0) }",
     "unsafe { __fseeko(stream, pos.add(1).read(), 0) }", "streams::stdio_ext::positioning",
     ("stdio", "stdio positioning forwards the requested offset and origin")),
    ("stdio", "streams.rs", "// Both types are i64 in the supported LP64 ABI.\n    unsafe { __ftello(stream) }",
     "// Both types are i64 in the supported LP64 ABI.\n    unsafe { __ftello(stream) }.max(0)", "streams::stdio_ext::positioning",
     ("stdio", "ftell preserves the signed delegate result")),
    ("stdio", "streams.rs", "let at = unsafe { __ftello(stream) };\n    if at < 0 {\n        return -1;",
     "let at = unsafe { __ftello(stream) };\n    if at < 0 {\n        unsafe { pos.write(0) };\n        return -1;", "streams::stdio_ext::positioning",
     ("stdio", "fgetpos writes only the returned position on success")),
    ("stdio", "stdio_ext.rs", "    f.stop_writing();\n    f.stop_reading();", "    f.stop_writing();",
     "streams::stdio_ext::discard_windows", ("stdio", "__fpurge discards both cursor windows and keeps the buffer")),
    ("stdio", "stdio_ext.rs", "ptr_mut_write(at, Tracked(flags), f | ERROR_BIT)",
      "ptr_mut_write(at, Tracked(flags), f | F_EOF)",
     "streams::stdio_ext::set_error_bit", ("stdio", "__fseterr changes only the error bit")),
    ("stdio", "stdio_ext.rs", "ptr_mut_write(at, Tracked(flags), f | ERROR_BIT);",
     "ptr_mut_write(at, Tracked(flags), f | ERROR_BIT);\n    unsafe { super::file(p.cast()) }.cookie.set(core::ptr::null_mut());",
     "streams::stdio_ext::set_error_bit", ("stdio", "stdio metadata frame keeps every live FILE member")),
    ("stdio", "stdio_ext.rs", "ptr_mut_write(at, Tracked(flags), f | ERROR_BIT);",
     "ptr_mut_write(at, Tracked(flags), f | ERROR_BIT);\n    let f = unsafe { super::file(p.cast()) };\n    if !core::ptr::eq(f.backend.get(), &super::DESCRIPTOR) && !core::ptr::eq(f.backend.get(), &super::FIRST_WRITE) {\n        f.cookie.set(core::ptr::null_mut());\n    }",
     "streams::stdio_ext::set_error_bit", ("stdio", "stdio metadata frame keeps every live FILE member")),
    ("stdio", "streams.rs", "c_int::from(unsafe { file(stream) }.failed())",
     "c_int::from(unsafe { file(stream) }.has(F_EOF))",
     "stream_lock::bounded_frame::status_entries", ("stdio", "stdio status returns the observed flag or descriptor")),
    ("stdio", "streams.rs", "unsafe { file(stream) }.clear(F_EOF | F_ERR);",
     "unsafe { file(stream) }.clear(F_EOF | F_ERR | F_SVB);",
     "stream_lock::bounded_frame::status_entries", ("stdio", "stdio status preserves all other flag bits")),
    ("stdio", "streams.rs", "if fd < 0 { fail(EBADF, -1) } else { fd }",
     "if fd < 0 { fail(EBADF, -1) } else { fail(unsafe { __errno_location().read() }, fd) }",
     "stream_lock::bounded_frame::status_entries", ("stdio", "stdio status accesses errno only on descriptor failure")),
    ("stdio", "streams.rs", "if fd < 0 { fail(EBADF, -1) } else { fd }",
     "if fd < 0 { fail(EINVAL, -1) } else { fd }",
     "stream_lock::bounded_frame::status_entries", ("stdio", "stdio status records EBADF on descriptor failure and otherwise preserves errno")),
    ("stdio", "streams.rs", "let _locked = unsafe { locked(stream) };\n    unsafe { __velc_raw_ferror(stream) }",
     "unsafe { __velc_raw_ferror(stream) }",
     "stream_lock::bounded_frame::status_entries", ("stdio_lock_frame", "stdio status enters the lock on the non-elided public path")),
    ("velc-c", "../../velc-thread/src/mask.rs", "Some(pid) => kill(pid, sig),", "Some(_pid) => kill(pgrp, sig),",
     "signal::group_signal", ("native_signals", "killpg selects the negated group and preserves the signal")),
    ("velc-c", "../../velc-thread/src/mask.rs", "write_word(old, public_word(word(old)))", "write_word(old, word(old))",
     "signal::change_mask", ("native_signals", "signal mask output hides all three private signals")),
    ("velc-c", "../../velc-thread/src/signal.rs", "change_legacy_mask(sig, true)",
     "change_legacy_mask(sig, false)", "signal::legacy_mask",
     ("native_signals", "legacy signal mask selects one signal and the block direction")),
    ("velc-c", "../../velc-thread/src/sigwait.rs", "point(130, mask as usize, 8, 0, 0, 0, 0)",
     "point(130, mask as usize, 7, 0, 0, 0, 0)", "signal::suspend", REGISTER),
    ("velc-c", "../../velc-thread/src/signal.rs", "let min = min_alt_stack(auxv::value(51));", "let min = 0;",
     "signal::alt_stack", ("native_signals", "sigaltstack validates the native minimum before calling Linux")),
    ("fsstat", "standalone.rs", "if unsafe { fstat_native(fd, &raw mut fs) } < 0 {\n        return -1;",
     "if unsafe { fstat_native(fd, &raw mut fs) } < 0 {\n        unsafe { out.cast::<u64>().write(0) };\n        return -1;",
     "filesystem_view", ("fsstat", "statvfs converts every native result word and preserves the caller frame")),
    ("tmpfile", "standalone.rs", "ret(raw(80, buf.as_ptr() as usize, 0, 0))",
     "buf[0] ^= 1;\n    ret(raw(80, buf.as_ptr() as usize, 0, 0))", "directory_descriptor",
     ("tmpfile", "fchdir forwards the procfd path unchanged")),
    ("fsstat", "standalone.rs", "favail:f.ffree,fsid", "favail:f.free,fsid", "filesystem_view",
     ("fsstat", "statvfs converts every native result word and preserves the caller frame")),
    ("tmpfile", "standalone.rs", "let r = raw(81, fd as usize, 0, 0);", "let r = raw(81, (fd ^ 1) as usize, 0, 0);",
     "directory_descriptor", ("tmpfile", "fchdir sends the original descriptor first")),
    ("spawn", "actions.rs", "ptr_mut_write(head, Tracked(&mut cell), null_mut());", "ptr_mut_write(head, Tracked(&mut cell), core::ptr::without_provenance_mut(8));",
     "actions::init_list", ("spawn_actions", "spawn action init clears the head")),
    ("spawn", "standalone.rs", "source: s,\n        ..NOTHING", "source: d,\n        ..NOTHING", "actions::descriptor_actions",
     ("spawn_actions", "spawn descriptor action preserves kind and both operands")),
    ("spawn", "actions.rs", "let Some((p, Tracked(one))) = block(order, path, last) else {\n        return 12;",
     "let Some((p, Tracked(one))) = block(order, path, last) else {\n        velc_base::errno::set_errno(0);\n        return 12;",
     "actions::descriptor_actions", ("spawn_actions", "spawn preserves the allocator errno effect")),
    ("fsmeta", "fsmeta.rs", "checks::chown_number(ChownCall::Descriptor),\n        fd as usize,", "checks::chown_number(ChownCall::Descriptor),\n        (fd ^ 1) as usize,",
     "descriptor_owner", ("fsmeta", "fchown sends the descriptor and both ownership words")),
    ("dirfd", "io.rs", "let r = raw(91, d, mode as usize, 0, 0);", "let r = raw(91, d, (mode ^ 1) as usize, 0, 0);",
     "io::descriptor_mode", ("dirfd", "fchmod sends the original descriptor and mode")),
    ("dirfd", "io.rs", "let r = raw(91, d, mode as usize, 0, 0);",
     "velc_base::errno::set_errno(0);\n    let r = raw(91, d, mode as usize, 0, 0);",
     "io::descriptor_mode", ("calls", "raw delegate sees the incoming errno")),
    ("thread_unit", "standalone.rs", "4 => -1,\n        _ => -2,", "4 => -2,\n        _ => -2,",
     "c11_sleep", ("thread_unit", "thrd_sleep maps interruption separately")),
    ("thread_unit", "standalone.rs", "match error(slept) {",
     "if !left.is_null() { unsafe { left.cast::<u8>().write(0) }; }\n    match error(slept) {",
     "c11_sleep", ("thread_unit", "thrd_sleep leaves the kernel remainder unchanged")),
    ("thread_unit", "standalone.rs", "fn thrd_yield() {\n    raw(24, [0; 6]);", "fn thrd_yield() {\n    raw(39, [0; 6]);", "c11_yield", NUMBER),
    ("dirfd", "io.rs", "Some(arg) => raw(12, arg, 0, 0, 0)", "Some(_arg) => raw(12, 1, 0, 0, 0)", "io::process_break", REGISTER),
    ("dirfd", "io.rs", "mknod(path, mode, dev.read())", "mknod(path, mode, dev.read() ^ 1)", "io::legacy_device", REGISTER),
    ("dirfd", "scan.rs", "let Some(sz) = get_plan(flags, n) else", "let Some(sz) = get_plan(0, n) else", "io::directory_records",
     ("dirfd", "posix_getdents refuses flags before calling Linux")),
    ("dirfd", "scan.rs", "ret(raw(217, fd as usize, buf as usize, sz, 0))",
     "let r = ret(raw(217, fd as usize, buf as usize, sz, 0));\n    if sz != 0 && !buf.is_null() { unsafe { buf.cast::<u8>().write(0) }; }\n    r",
     "io::directory_records", ("dirfd", "posix_getdents preserves a kernel-written byte")),
    ("confquery", "standalone.rs", "    total\n}\n#[verifier::assume_unsupported_attributes]", "    total.saturating_sub(1)\n}\n#[verifier::assume_unsupported_attributes]",
     "string_setting", ("confquery", "confstr returns the complete length with its terminator")),
    ("confquery", "standalone.rs", "page_size(auxv::find(6).0)", "page_size(auxv::find(5).0)", "kernel_page_size", ("confquery", "getpagesize queries AT_PAGESZ")),
    ("velc-c", "../../velc-base/src/raw.rs", "tc.with_addr(tc.addr() + checks::ERRNO_OFFSET) as *mut c_int",
     "tc.with_addr(tc.addr() + checks::ERRNO_OFFSET + 4) as *mut c_int", "error_slots", ("velc-c", "errno_location returns the current record field")),
    ("velc-c", "../../velc-base/src/raw_checks.rs", "if stack==0 {None}else{Some(160)}", "if stack==0 {None}else{Some(156)}",
     "error_slots", ("velc-c", "h_errno_location selects the process or thread field")),
    ("thread_unit", "standalone.rs", "(*current()).cancel_buf = (*node).next;\n        if run != 0 {\n            ((*node).run)((*node).arg);\n        }",
     "if run != 0 {\n            ((*node).run)((*node).arg);\n        }\n        (*current()).cancel_buf = (*node).next;", "cleanup_record",
     ("thread_unit", "cleanup pop unlinks before calling exactly once")),
    ("thread_unit", "standalone.rs", "((*node).run)((*node).arg);",
     "((*node).run)((*node).arg);\n            velc_base::errno::set_errno(0);",
     "cleanup_record", ("thread_unit", "cleanup pop preserves the callback errno effect")),
    ("thread_unit", "standalone.rs", "((*node).run)((*node).arg);",
     "(*node).run = bounded::fixed_callback;\n            ((*node).run)((*node).arg);",
     "cleanup_record", ("thread_unit", "cleanup pop dispatches the stored callback")),
    ("thread_unit", "standalone.rs", "run,\n            arg,\n            next: (*p).cancel_buf,",
     "run,\n            arg: ptr::null_mut(),\n            next: (*p).cancel_buf,", "cleanup_record",
     ("thread_unit", "cleanup push links and records the argument")),
    ("thread_unit", "standalone.rs", 'extern "C" fn __velc_self() -> *mut Thread {\n    current()\n}\nverus! {\n#[cfg(target_arch = "x86_64")]\n#[verifier::assume_unsupported_attributes]\n#[unsafe(no_mangle)]\nextern "C" fn __velc_self() -> (p: *mut u8)\n    ensures p@.addr > 0, p@.addr % 8 == 0,\n{\n    current_record()\n}',
     'extern "C" fn __velc_self() -> *mut Thread { ptr::null_mut() }\nverus! {\n#[cfg(target_arch = "x86_64")]\n#[verifier::assume_unsupported_attributes]\n#[unsafe(no_mangle)]\nextern "C" fn __velc_self() -> (p: *mut u8)\n    ensures p@.addr > 0, p@.addr % 8 == 0,\n{ ptr::null_mut() }',
     "reads_self", ("thread_unit", "thread self returns the installed record")),
    ("linux", "locks.rs", "fcntl(fd, F_GETFD)", "fcntl(fd, F_GETFD + 1)",
     "locks::stream_descriptor", ("locks", "isastream asks only for descriptor flags")),
    ("linux", "linux.rs", "sysconf(checks::legacy_conf(checks::LegacyConf::Online)) as i32",
     "sysconf(checks::legacy_conf(checks::LegacyConf::Configured)) as i32", "linux::legacy_capacity",
     ("linux", "legacy capacity selects the matching sysconf query")),
    ("cpuclock", "standalone.rs", "convert_elapsed(seconds_difference(t, base))",
     "convert_elapsed(seconds_difference(base, t))", "elapsed_seconds",
     ("cpuclock", "difftime sends the signed difference to the native conversion")),
    ("intparse", "standalone.rs", "cells.iter().zip(encoded.iter()).take(n + 1)",
     "cells.iter().zip(encoded.iter()).take(7)", "encode_l64",
     ("intparse", "l64a sets the digit prefix and keeps every later byte")),
    ("velc-alloc", "allocator.rs", "Some(n) => unsafe { public::realloc(p, n) },",
     "Some(n) => unsafe { public::realloc(p, n ^ 1) },", "allocator::resize_product",
     ("reallocarray", "reallocarray delegates the product only when it fits")),
    ("mb", "lib.rs", "initial(unsafe { st.as_ref() }.map(|st| st.word))",
     "initial(unsafe { st.as_ref() }.map(|st| st.reserved))", "multibyte::initial_state", ("mb", "mbsinit inspects only the first state word")),
    ("mb", "locale_ext.rs", "record(168).cast()", "record(160).cast()", "multibyte::locale_ext::locale_answers",
     ("locale_ext", "locale query uses the native thread locale slot")),
    ("mb", "locale_ext.rs", "let [ctype, ..] = &current().maps;", "let [ctype, ..] = &GLOBAL.maps;",
     "multibyte::locale_ext::locale_answers", ("locale_ext", "locale width uses the selected character type")),
    ("mb", "locale_ext.rs", "!ctype.load(Ordering::Relaxed).is_null()",
     "!core::ptr::eq(current(), &DEFAULT_CTYPE) && !ctype.load(Ordering::Relaxed).is_null()",
     "multibyte::locale_ext::locale_answers", ("locale_ext", "locale width uses the selected character type")),
    ("mb", "locale_ext.rs", "LConv { decimal_point: &[b'.', 0],", "LConv { decimal_point: &[b',', 0],",
     "multibyte::locale_ext::locale_answers", ("locale_ext", "localeconv returns the musl decimal point")),
    ("mb", "locale_ext.rs", "_ => unsafe { &*p },",
     "_ => if core::ptr::eq(p, &DEFAULT_CTYPE) { &POSIX } else { unsafe { &*p } },",
     "multibyte::locale_ext::duplicate_locale", ("locale_ext", "duplocale copies every selected category pointer")),
    ("mb", "locale_ext.rs", "let builtin = [&POSIX, &UTF8, &DEFAULT, &DEFAULT_CTYPE];",
     "let builtin = [&POSIX, &UTF8, &DEFAULT, &DEFAULT];",
     "multibyte::locale_ext::locale_lifetimes", ("locale_ext", "freelocale releases only allocated handles")),
    ("mb", "locale_ext.rs", "1 => selected().swap(null_mut(), Ordering::Relaxed),",
     "1 => selected().swap((&raw const POSIX).cast_mut(), Ordering::Relaxed),",
     "multibyte::locale_ext::locale_lifetimes", ("locale_ext", "uselocale installs the requested locale or leaves the selector alone")),
    ("wctype", "standalone.rs", "btow(c as u8, c == -1,", "btow(c as u8, false,",
     "byte_conversions", ("wctype", "btowc follows musl's byte and EOF policy")),
    ("wctype", "standalone.rs", "btow(c as u8, c == -1,",
     "velc_base::errno::set_errno(1);\n    btow(c as u8, c == -1,",
     "byte_conversions", ("wctype", "byte conversion preserves errno at the locale query")),
    ("wctype", "standalone.rs", "wtob(c, unsafe { __ctype_get_mb_cur_max() } == 1)", "wtob(c, true)",
     "byte_conversions", ("wctype", "wctob follows musl's code-unit policy")),
    ("postimer", "callback.rs", "timer.id.fetch_or(i32::MIN, AcqRel);", "timer.id.fetch_or(0, AcqRel);",
     "callback::handle_operations", ("postimer_handles", "timer_delete marks the owner before waking it")),
    ("postimer", "callback.rs", "Some(timer) => (timer.id.load(Relaxed) & i32::MAX) as usize,",
     "Some(timer) => ((timer.id.load(Relaxed) & i32::MAX) as usize) ^ usize::from(!core::ptr::fn_addr_eq(timer.function, bounded::probe as Function)),",
     "callback::handle_operations", REGISTER),
    ("postimer", "standalone.rs", "finish(syscall(224, id, value as usize, 0, 0), false)",
     "finish(syscall(224, id, 0, 0, 0), false)", "callback::handle_operations", REGISTER),
    ("postimer", "standalone.rs", "finish(syscall(224, id, value as usize, 0, 0), false)",
     "let r = finish(syscall(224, id, value as usize, 0, 0), false); unsafe { value.cast::<u8>().write(0) }; r",
     "callback::handle_operations", ("postimer_handles", "timer handle operations leave the delegated output and caller frame unchanged")),
    ("postimer", "standalone.rs", "finish(syscall(224, id, value as usize, 0, 0), false)",
     "unsafe { value.cast::<u8>().write(0) }; finish(syscall(224, id, value as usize, 0, 0), false)",
     "callback::handle_operations", ("postimer_handles", "timer output reaches the kernel unchanged")),
    ("postimer", "standalone.rs", "finish(syscall(225, id, 0, 0, 0), false)",
     "finish(syscall(226, id, 0, 0, 0), false)", "callback::handle_operations", NUMBER),
    ("postimer", "standalone.rs", "id,\n            flags as isize as usize,", "id,\n            0,",
     "callback::handle_operations", REGISTER),
    ("ipc", "standalone.rs", "key_bits(st.ino, st.dev, id as u32)", "key_bits(st.dev, st.ino, id as u32)",
     "file_key", ("ipc", "ftok joins the inode, device and project bits")),
    ("sem", "standalone.rs", "unsafe { place(p, count, waiters, flag, inv) };", "unsafe { place(p, count, waiters, flag ^ 128, inv) };",
     "initialize", ("sem", "sem_init writes only the three musl words")),
    ("sem", "standalone.rs", "fn sem_destroy(_p: *mut Sem) -> (r: i32)\n    ensures r == 0,\n{\n    0\n}",
     "fn sem_destroy(_p: *mut Sem) -> (r: i32)\n    ensures r == 0,\n{\n    -1\n}",
     "destroy", ("sem", "sem_destroy is a no-op")),
    ("sem", "standalone.rs", "unsafe { store(out, value) };", "unsafe { store(out, value ^ 1) };",
     "observe_count", ("sem", "sem_getvalue drops the waiter bit")),
    ("posix", "posix.rs", "unsafe { __fstatat(fd, path, out, flags) }", "unsafe { __fstatat(fd, path, out, flags ^ 0x100) }",
     "stat_compat", ("posix", "legacy stat forwards to the matching C entry")),
    ("posix", "posix.rs", "unsafe { __fstatat(fd, path, out, flags) }",
     "unsafe { let r = __fstatat(fd, path, out, flags); __errno_location().write(0); r }",
     "stat_compat", ("posix", "legacy stat retains the delegate errno")),
    ("posix", "posix.rs", "unsafe { __fstatat(fd, path, out, flags) }",
     "unsafe { let r = __fstatat(fd, path, out, flags); out.cast::<u8>().write(0); r }",
     "stat_compat", ("posix", "legacy stat leaves the delegate's output and caller frame unchanged")),
    ("posix", "posix.rs", "unsafe { __fstatat(fd, path, out, flags) }",
     "unsafe { out.cast::<u8>().write(0); __fstatat(fd, path, out, flags) }",
     "stat_compat", ("posix", "legacy stat output reaches the delegate unchanged")),
    ("dirfd", "io.rs", "unsafe { fchmodat(-100, path, mode, 0x100) }",  "unsafe { fchmodat(-100, path, mode, 0) }",
     "io::symbolic_link_mode", ("dirfd", "lchmod preserves the symbolic link")),
    ("dirfd", "io.rs", "unsafe { fchmodat(-100, path, mode, 0x100) }",
     "unsafe { let r = fchmodat(-100, path, mode, 0x100); set_errno(1); r }",
     "io::symbolic_link_mode", ("dirfd", "lchmod retains the delegate errno")),
    ("posixmq", "standalone.rs", "if unlink && e==1 {13} else {e}", "e",
     "unlink_name", ("posixmq", "mq_unlink maps EPERM to EACCES")),
]
# Extra controls for the x86-64 rollout, without changing the AArch64 suite.
X86_ROWS = [
    ("avl", "standalone.rs", "ptr_mut_write(slot, Tracked(&mut *cell), p);", "", "insert_into_any_tree", ("avl", "check(root, 0, 7, 3).1 == set | 1 << k")),
    ("mb", "lib.rs", "unsafe { send(d, c, mode()) }", "unsafe { send(d, c ^ 1, mode()) }", "multibyte::write_character", ("mb", "a == b && errno == unsafe { ERROR }")),
    ("mb", "uchar.rs", "*w = 0;\n                return err();", "return err();", "multibyte::write_utf16", ("mb", "r == expected && state.word == word")),
    ("velc-base", "buffer.rs", "buf.len = len;", "buf.len = len.saturating_sub(1);", "buffer::filled", ("buffer", "buf.len() == len && len <= buf.cap")),
    ("velc-c", "pthread.rs", "decode_mutex_type(*a)", "decode_mutex_type(*a ^ 1)", "word_getters", ("velc-c", "r == 0 && out as u32 == want")),
    ("velc-c", "../../velc-math/src/complex.rs", "decode_binary64(flip64(encode_binary64(a.im)))", "a.im", "double_parts", ("velc-c", "bits(conj(z)) == (x.to_bits(), (-y).to_bits())")),
    ("velc-c", "../../velc-os/src/rng.rs", "y = sub64(y, 1.0);", "y = sub64(y, 0.5);", "stdlib::numbers48", ("rng", "rand48 projects the advanced state")),
    ("search", "table.rs", "let r = find(item, lent, new, t,", "let r = find(item, lent, false, t,", "table_of_any_keys", ("search", "search_r(item(0), 1, &mut out, &mut h, Tracked::assume_new()) == 1")),
    ("thread_sync_extra", "standalone.rs", "ptr_mut_write(p, Tracked(slot), 0);", "ptr_mut_write(p, Tracked(slot), 16);", "spin", ("thread_sync_extra", "pthread_spin_init(p.cast(), kani::any(), Tracked::assume_new()) == 0 && word[0] == 0")),
    ("wctype", "standalone.rs", "ensures r == class_answer(c, 1), { iswalnum(c) }", "ensures r == class_answer(c, 1), { iswalpha(c) }", "locales", ("wctype", "a == b && COUNT == 2 && ASKED[0].0 == c && ASKED[0].1 == row + 1")),
    ("wctype", "standalone.rs", "ensures r == class_answer(c, 10), { iswspace(c) }", "ensures r == class_answer(c, 10), { iswblank(c) }", "locales", ("wctype", "a == b && COUNT == 0")),
    ("execpath", "standalone.rs", "ret(raw(98, who as usize, usage as usize, 0, 0))", "ret(raw(98, 0, usage as usize, 0, 0))", "all", REGISTER),
    ("dirfd", "io.rs", "duplicate(33, old, new, 0)", "duplicate(33, new, old, 0)", "io::third_descriptor", WORD),
    ("event", "standalone.rs", "ctl_id(0),", "ctl_id(1),", "all", NUMBER),
    ("event", "standalone.rs", "r = point(232, args);", "r = point(281, args);", "fallbacks", STEP),
    ("inotify", "standalone.rs", "raw(Op::Remove, word(fd), word(wd), 0)", "raw(Op::Add, word(fd), word(wd), 0)", "all", NUMBER),
    ("inotify", "standalone.rs", "retry(r, flags) {", "retry(r, 0) {", "fallbacks", TRACE),
    ("linux", "linux.rs", "ret(point(34, 0, 0, 0, 0, 0, 0))", "ret(call(34, 0, 0, 0))", "linux::all", POINT),
    ("linux", "linux.rs", "ret(call(11, addr as usize, n, 0))", "ret(call(11, addr as usize, n ^ 1, 0))", "linux::unmap", REGISTER),
    ("linux", "linux.rs", "let probe = call(72, d, F_DUPFD_CLOEXEC as usize, 0);",
     "let probe = call(72, d, F_DUPFD_CLOEXEC as usize, arg);", "linux::duplicate_closed_on_exec", WORD),
    ("linux", "linux.rs", "if owner.kind == 2 {", "if owner.kind == 1 {", "linux::owner", RESULT),
    ("rt", "lib.rs", "point(0, fd as usize, buf as usize, len, 0, 0, 0)",
     "point(0, fd as usize, buf as usize, len ^ 1, 0, 0, 0)", "all", REGISTER),
    ("rt", "lib.rs", "closed(unsafe { point(3, fd as usize, 0, 0, 0, 0, 0) })",
     "wrap(unsafe { point(3, fd as usize, 0, 0, 0, 0, 0) }) as c_int", "closing", RESULT),
    ("velc-c", "../../velc-thread/src/mask.rs", "sys(62, pid as usize, sig as usize, 0, 0)",
     "sys(62, sig as usize, pid as usize, 0, 0)", "all", REGISTER),
    ("fsmeta", "fsmeta.rs", "path_chown(ChownCall::Follow, path, uid, gid)",
     "path_chown(ChownCall::NoFollow, path, uid, gid)", "all", NUMBER),
    ("ipc", "standalone.rs", "if !sem_count(n) {", "if !sem_count(0) {", "semaphores", TRACE),
    ("termios", "standalone.rs", "ret(ioc(fd, 0x540a, a as usize))", "ret(ioc(fd, 0x540b, a as usize))", "all", REGISTER),
    ("termios", "standalone.rs", "Some(0x5402+action as usize)", "Some(0x5403+action as usize)", "attributes", REGISTER),
    ("identity", "standalone.rs", "read_res_ids(ReadId::Group, real_out, effective, saved)",
     "read_res_ids(ReadId::User, real_out, effective, saved)", "all", NUMBER),
    ("memadvice", "standalone.rs", "call(Op::Lock, p as usize, n, 0, false)", "call(Op::Unlock, p as usize, n, 0, false)", "all", NUMBER),
    ("memadvice", "standalone.rs", "if !advise_kernel(a) {", "if !advise_kernel(0) {", "advice", ("memadvice", "r == 0 && unsafe { calls::COUNT == 0 && calls::ERRNO == before }")),
    ("net_unit", "sockets.rs", "if checks::socket_fallback(r, kind) {", "if checks::socket_fallback(r, 0) {", "new_socket", ("calls", "self.at < COUNT")),
    ("vector", "vector.rs", "positional(328, fd, iov, count, offset, checks::RWF_NOAPPEND)",
     "positional(328, fd, iov, count, offset, 0)", "write_at", WORD),
    ("postimer", "standalone.rs", "syscall(100, out as usize, 0, 0, 0)", "syscall(100, 0, 0, 0, 0)", "all", REGISTER),
    ("posix", "checks.rs", "(if flags==0{264}else{316},", "(if flags==0{316}else{264},", "rename_with_flags", NUMBER),
    ("posix", "posix.rs", "sys4(nr, first, second, 0, 0)", "sys4(nr, first ^ 1, second, 0, 0)", "adjusted_clock", REGISTER),
    ("posix", "posix.rs", "checks::raw_errno(raw_sleep(clock, flags, req, rem))",
     "checks::raw_errno(raw_sleep(clock, flags ^ 1, req, rem))", "waiting", STEP),
    ("posix", "posix.rs", "usec: checks::micros(t.nsec),", "usec: t.nsec,", "file_times", ("posix", "a == w && b == x && c == y && d == z")),
    ("procfd", "standalone.rs", "raw(73, fd as usize, op as usize, 0)", "raw(73, op as usize, fd as usize, 0)", "all", REGISTER),
    ("sysadmin", "standalone.rs", "auxv::find(23).0 != 0 || auxv::find(11).0 != auxv::find(12).0", "auxv::find(11).0 != auxv::find(12).0", "secure", ("sysadmin", "issetugid() == if uid == euid && gid == egid && safe == 0 { 0 } else { 1 }")),
    ("thread_meta", "standalone.rs", "sched_status(raw(sched_number(SchedCall::Yield), [0; 6]))",
     "sched_status(raw(sched_number(SchedCall::Min), [0; 6]))", "all", NUMBER),
    ("thread_meta", "reference_disposition.rs", "concurrency_result(value)", "concurrency_result(0)", "constants", ("thread_meta", "pthread_setconcurrency(n) == if n < 0 { 22 } else if n > 0 { 11 } else { 0 }")),
]


def closed(text, at):
    """From the first bracket on, up to the one that closes it."""
    depth = 0
    for i in range(at, len(text)):
        depth += (text[i] in "{([") - (text[i] in "})]")
        if depth == 0 and text[i] in "})]":
            return text[at:i + 1]
    return text[at:]


def body(text, name):
    """The text of a harness, or of a function beside it, however a macro writes it."""
    if m := re.search(rf"^(?:pub )?(?:unsafe )?(?:extern \"C\" )?fn {name}\b[^{{;]*\{{", text, re.M) or re.search(rf"^    {name} \{{", text, re.M):
        return closed(text, m.end() - 1)
    if m := re.search(rf"^(\w+)!\({name},[^;]*;", text, re.M):
        made = re.search(rf"macro_rules! {m[1]} \{{", text)
        return m[0] + closed(text, made.end() - 1)
    return ""


def used(name, text):
    """The text of a harness, of its stubs and of the functions of its file that it uses."""
    todo, seen = [name], {}
    # Its stubs are named above it.
    head = re.search(rf"((?:^ *#\[.*\]\n)+)^ *fn {name}\(", text, re.M)
    todo += re.findall(r"\w+(?=\)\])", head[1]) if head else []
    while todo:
        if (one := todo.pop()) in seen:
            continue
        seen[one] = body(text, one)
        todo += {w for w in re.findall(r"\b[a-z_]\w*\b", seen[one]) if w not in seen and re.search(rf"\bfn {w}\b", text)}
    return "\n".join(seen.values()) if seen[name] else ""


def limits(whole):
    """What in the text of a harness may leave a value out."""
    found = [m for m in re.findall(r"kani::assume\((.*)\);", whole)
             # Which of all words is compared, and a field of two bits.
             if not re.fullmatch(r"at < (?:\d+|\w+\.len\(\))|mode < 4", m)]
    # `calls::same` is for `flows!`, where the answers of the kernel and their number have limits.
    return found + re.findall(r"any_where\(.*|calls::(?:same|start)\b|\"(?:status|status_point|error)\"", whole)


def kinds(unit, arch):
    """Of every exported function that harnesses check: an empty text if they do for all inputs, else the limit.

    A function counts as checked for all inputs only if COMPLETE names it, its harness names it and
    runs every time, and nothing in the harness leaves a value out. Kani itself fails if a loop goes on
    after its bound, unless an option says no, and `command` has none.
    """
    source = "reallocarray" if unit == "velc-alloc" else unit
    path = ROOT / f"verification/bounded/{source}.rs"
    if not path.exists():
        return {}
    text = path.read_text()
    for extra in {"dirfd": ("directory.rs",), "linux": ("locks.rs",), "mb": ("locale_ext.rs",),
                  "postimer": ("postimer_handles.rs",), "spawn": ("spawn_actions.rs",),
                  "velc-c": ("rng.rs", "native_signals.rs")}.get(unit, ()):
        text += path.with_name(extra).read_text()
    text = re.sub(r"//.*", "", text)
    found = {}
    for harness, rows in re.findall(r"^calls! \{ (\w+),[^\n]*\n(.*?)^\}", text, re.M | re.S):
        names = [h for h in set(HARNESSES.get(unit, "").split()) | set(X86.get(unit, "").split())
                 if h.rpartition("::")[2] == harness]
        if len(names) != 1:
            raise SystemExit(f"{unit}: cannot identify calls! harness {harness}")
        if enabled(arch, unit, names[0]):
            for target, kind, name in re.findall(
                r'^    (?:#\[cfg\(target_arch = "(aarch64|x86_64)"\)\]\n    )?(call|point|plain|status|status_point|error) (\w+)\(',
                rows, re.M,
            ):
                if not target or target == arch:
                    found[name] = "" if kind in ("call", "point", "plain") else "the kernel answers zero or an error"
    for harness, names in COMPLETE.get(unit, {}).items():
        whole = used(harness.rpartition("::")[2], text)
        cut = [] if (unit, harness) in HARMLESS else limits(whole)
        if harness not in HARNESSES.get(unit, "").split():
            cut.append("it does not run every time")
        cut += [f"it does not name {n}" for n in names.split() if not re.search(rf"\b{n}\b", whole)]
        if cut:
            raise SystemExit(f"COMPLETE names {unit}::{harness}, but: {'; '.join(cut)}")
        if enabled(arch, unit, harness):
            found |= dict.fromkeys(names.split(), "")
    if arch == "aarch64" or set(HARNESSES.get(unit, "").split()) <= set(X86.get(unit, "").split()):
        found.update(LIMITED.get(unit, {}))
    if arch == "x86_64":
        for harness, scope in X86_LIMITED.get(unit, {}).items():
            if enabled(arch, unit, harness):
                whole = used(harness.rpartition("::")[2], text)
                if missing := [n for n in scope if not re.search(rf"\b{n}\b", whole)]:
                    raise SystemExit(f"{unit}::{harness} does not name {missing}")
                found.update(scope)
    return found


def command(kani, tree, target, harness):
    env = {**os.environ, "PATH": f"{kani}/bin:{os.environ['PATH']}", "CARGO_TARGET_DIR": str(target)}
    module, _, name = harness.rpartition("::")
    path = "::".join(filter(None, (module, "bounded", name)))
    # Values in these frames may be legally uninitialized on a non-writing route.
    uninit = ["-Z", "uninit-checks"] if harness in {
        "filesystem_view", "streams::stdio_ext::unread_window", "string_setting",
        "initialize", "observe_count", "stat_compat", "file_key", "callback::handle_operations",
    } else []
    run = subprocess.run([f"{kani}/bin/cargo-kani", "kani", "-Z", "stubbing", "-Z", "unstable-options",
                          *uninit, "--ignore-global-asm", "--exact", "--harness", path],
                         cwd=tree, env=env, text=True, capture_output=True)
    return run.returncode, run.stdout + run.stderr


def package(place, name, source, uses, vstd, more=""):
    """uses: {name of a crate below: its directory}"""
    place.mkdir(parents=True, exist_ok=True)
    below = "".join(f'{n} = {{ path = "{p}" }}\n' for n, p in uses.items())
    (place / "Cargo.toml").write_text(f"""[package]
name = "{name}"
version = "0.0.0"
edition = "2024"
[lib]
path = "{source}"
[dependencies]
vstd = {{ path = "{vstd}", default-features = false }}
{below}[lints.rust]
unexpected_cfgs = "allow"
{more}""")


def crate(place, tree, unit, vstd):
    """A package of the unit, or of such a crate, and one of each crate that units import: Kani makes its own libraries of them."""
    below, graph = {}, crates.graph()
    for name, uses in graph.items():
        if name == unit:
            return package(place, place.name, f"{tree}/{name}/src/lib.rs", {u: below[u] for u in below if u.replace("_", "-") in uses}, vstd, "[workspace]\n")
        at = place / "below" / name
        package(at, name.replace("-", "_"), f"{tree}/{name}/src/lib.rs", {u: below[u] for u in below if u.replace("_", "-") in uses}, vstd)
        below[name.replace("-", "_")] = at
    package(place, place.name, f"{tree}/velc-{unit}/src/standalone.rs", below, vstd, "[workspace]\n")


def wrong_source(root, unit, file):
    return root / f"crates/velc-{unit.removeprefix('velc-')}/src/{file}"


# Kani 0.69's initialization pass cannot lower even a stubbed or unreachable
# inline-asm terminator. In the checker copy only, fail closed at that exact
# instruction; the adapter and native number translation are unchanged.
ARM_GATE = ("base", "arch/syscall.rs", "out", '''asm!("svc 0", in("x8") number, inlateout("x0") a => out, in("x1") b,
             in("x2") c, in("x3") d, in("x4") e, in("x5") f, options(nostack));''')
INIT_ASM = {
    ("fsstat::filesystem_view", "x86_64"): [("fsstat", "standalone.rs", "r", '''asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,
 lateout("rcx")_,lateout("r11")_,options(nostack));''')],
    ("fsstat::filesystem_view", "aarch64"): [ARM_GATE],
    ("posix::stat_compat", "x86_64"): [("posix", "posix.rs", "r", '''asm!("syscall", inlateout("rax") nr => r, in("rdi") a, in("rsi") b, in("rdx") c,
            in("r10") d, in("r8") e, lateout("rcx") _, lateout("r11") _, options(nostack));''')],
    ("posix::stat_compat", "aarch64"): [ARM_GATE],
    ("postimer::callback::handle_operations", "x86_64"): [
        ("postimer", "standalone.rs", "out", 'asm!("syscall",inlateout("rax")out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));'),
        ("postimer", "callback.rs", "", 'asm!("mov rsp, [{}]", "call {}", "ud2", in(reg) stack, sym serve, in("rdi") timer, options(noreturn));'),
        ("postimer", "callback.rs", "", 'asm!("mov [{}], rsp", "call {}", "ud2", in(reg) stack, sym serve, in("rdi") timer, options(noreturn));'),
    ],
    ("postimer::callback::handle_operations", "aarch64"): [
        ARM_GATE,
        ("postimer", "callback.rs", "", 'asm!("ldr x9, [x1]", "mov sp, x9", "bl {}", "brk #1", sym serve, in("x0") timer, in("x1") stack, options(noreturn));'),
        ("postimer", "callback.rs", "", 'asm!("mov x9, sp", "str x9, [x1]", "bl {}", "brk #1", sym serve, in("x0") timer, in("x1") stack, options(noreturn));'),
    ],
}

CLEANUP_DISPATCH = "((*node).run)((*node).arg);"
STAGED = {name for name, _ in INIT_ASM} | {"thread_unit::cleanup_record"}


def stage_bounded_boundary(root, name, arch):
    for unit, file, result, instruction in INIT_ASM.get((name, arch), ()):
        source = wrong_source(root, unit, file)
        text = source.read_text()
        at = unique_anchor(text, instruction)
        trap = 'unreachable!("native instruction outside the bounded adapter")'
        refused = '{ ' + result + ' = ' + trap + '; }' if result else trap
        source.write_text(text[:at] + refused + text[at + len(instruction):])
    if name == "thread_unit::cleanup_record":
        # Keep the actual pointer and argument expressions. Only the external
        # callback call is replaced, so Kani never invokes an arbitrary address.
        source = wrong_source(root, "thread_unit", "standalone.rs")
        text = source.read_text()
        at = unique_anchor(text, CLEANUP_DISPATCH)
        source.write_text(text[:at] + "bounded::observe_dispatch((*node).run, (*node).arg);"
                          + text[at + len(CLEANUP_DISPATCH):])


def check_anchors():
    unique_anchor(wrong_source(ROOT, "thread_unit", "standalone.rs").read_text(), CLEANUP_DISPATCH)
    for entries in INIT_ASM.values():
        for unit, file, _, instruction in entries:
            unique_anchor(wrong_source(ROOT, unit, file).read_text(), instruction)
    for unit, file, right, _, harness, _ in ROWS + X86_ROWS:
        source = wrong_source(ROOT, unit, file)
        try:
            unique_anchor(source.read_text(), right)
        except (OSError, ValueError) as error:
            raise SystemExit(f"{unit}::{harness} {file}: stale bounded row: {error}") from None


def part_of(names, part):
    k, n = map(int, part.split("/"))
    if not 0 <= k < n:
        raise SystemExit(f"no part {part}")
    return names[k::n]


def wrong_of(controls, names):
    return [i for i, row in enumerate(controls) if f"{row[0]}::{row[4]}" in names]


def check_parts(workflow):
    """The parts of each bounded job of ci.yml have every harness and wrong version exactly once."""
    for arch, controls in (("aarch64", ROWS), ("x86_64", ROWS + X86_ROWS)):
        job = re.search(rf"^  {arch}-bounded:\n((?:    .*\n|\n)*)", workflow, re.M)
        parts = job and re.search(r"^        part: \[(.+)\]$", job[1], re.M)
        if not parts or "BOUNDED_PART: ${{ matrix.part }}" not in job[1]:
            raise SystemExit(f"ci.yml: {arch}-bounded has no parts")
        names = [f"{u}::{h}" for u, hs in native_harnesses(arch).items() for h in hs.split()]
        ran = collections.Counter()
        for part in parts[1].split(", "):
            chosen = part_of(names, part)
            ran.update(chosen + wrong_of(controls, chosen))
        if ran != collections.Counter(names + wrong_of(controls, names)):
            raise SystemExit(f"ci.yml: the parts of {arch}-bounded do not run each check once")


def assertion_refused(log, expected):
    """An exact failed property at the stated harness file, even if other checks failed."""
    stem, assertion = expected
    for failed in re.split(r"^Failed Checks: ", log, flags=re.M)[1:]:
        description, _, location = failed.partition('\n File: "')
        file = re.match(r'[^"\n]*verification/bounded/([^/"\n]+)\.rs",', location)
        if file and file[1] == stem and " ".join(description.removeprefix("assertion failed: ").split()) == assertion:
            return True
    return False


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--arch", required=True, choices=("aarch64", "x86_64"))
    cli.add_argument("--kani", required=True, type=pathlib.Path)
    cli.add_argument("--vstd", required=True, type=pathlib.Path)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--long", action="store_true", help="run the harnesses in LONG")
    cli.add_argument("harnesses", nargs="*", help="UNIT::NAME or UNIT::MODULE::NAME")
    args = cli.parse_args()
    if (platform.system(), platform.machine()) != ("Linux", args.arch):
        cli.error(f"--arch {args.arch} needs a native Linux runner")
    check_anchors()
    check_parts((ROOT / ".github/workflows/ci.yml").read_text())
    for arch, rows in (("aarch64", ROWS), ("x86_64", X86_ROWS)):
        for unit, _, _, _, harness, _ in rows:
            if not enabled(arch, unit, harness):
                raise SystemExit(f"wrong version has no default harness on {arch}: {unit}::{harness}")
    controls = ROWS + (X86_ROWS if args.arch == "x86_64" else [])
    if missing := {f"{unit}::{h}" for unit, hs in X86.items() for h in hs.split()} - {
        f"{unit}::{h}" for unit, _, _, _, h, _ in ROWS + X86_ROWS
    }:
        raise SystemExit(f"x86-64 harnesses without a wrong version: {sorted(missing)}")
    kani, vstd, out = args.kani.resolve(), args.vstd.resolve(), args.out.resolve()
    version = subprocess.run([f"{kani}/bin/cargo-kani", "--version"], text=True, capture_output=True, check=True).stdout
    if VERSION not in version:
        raise SystemExit(f"Kani {VERSION} is needed, not {version.strip()}")
    chosen = native_harnesses(args.arch, args.long)
    names = args.harnesses or [f"{u}::{h}" for u, hs in chosen.items() for h in hs.split()]
    for name in names:
        unit, _, harness = name.partition("::")
        if not (enabled(args.arch, unit, harness, args.long) or args.harnesses and enabled(args.arch, unit, harness, True)):
            cli.error(f"{name} is not listed for {args.arch}")
    if not (args.harnesses or args.long):
        names = part_of(names, os.environ.get("BOUNDED_PART") or "0/1")
    if not names:
        cli.error(f"no harnesses selected for {args.arch}")

    def good(name):
        unit, harness = name.split("::", 1)
        place = out / name.replace("::", "-")
        tree = ROOT
        if name in STAGED:
            for part in ("crates", "verification/bounded"):
                shutil.rmtree(place / part, ignore_errors=True)
                shutil.copytree(ROOT / part, place / part)
            stage_bounded_boundary(place, name, args.arch)
            tree = place
        crate(place, tree / "crates", unit, vstd)
        target = place / "target" if ARM_GATE in INIT_ASM.get((name, args.arch), ()) else out / "target"
        code, log = command(kani, place, target, harness)
        (place / "log").write_text(log)
        done = "Complete - 1 successfully verified harnesses, 0 failures, 1 total." in log
        return name, None if code == 0 and done else log[-1500:]

    def wrong(at):
        unit, file, right, bad, harness, expected = row = controls[at]
        if isinstance(expected, dict):
            expected = expected[args.arch]
        place = out / f"wrong{at}"
        shutil.rmtree(place, ignore_errors=True)
        for part in ("crates", "verification/bounded"):
            shutil.copytree(ROOT / part, place / part)
        source = wrong_source(place, unit, file)
        text = source.read_text()
        try:
            start = unique_anchor(text, right)
        except ValueError as error:
            return row, f"stale row: {error}"
        source.write_text(text[:start] + bad + text[start + len(right):])
        name = f"{unit}::{harness}"
        if name in STAGED:
            stage_bounded_boundary(place, name, args.arch)
        crate(place, place / "crates", unit, vstd)
        # A changed dependency has the same package name as the original. Cargo can
        # reuse the original artifact when the copied sources have older timestamps.
        target = place / "target" if ARM_GATE in INIT_ASM.get((name, args.arch), ()) or ".." in pathlib.Path(file).parts else out / "target"
        code, log = command(kani, place, target, harness)
        (place / "log").write_text(log)
        failed = ("0 successfully verified harnesses, 1 failures, 1 total" in log
                  and assertion_refused(log, expected))
        return row, None if code > 0 and failed else f"expected assertion {expected}: " + log[-1000:]

    def timed(check, item):
        start = time.monotonic()
        result = check(item)
        # What the next division into parts is made from.
        print(f"TIME {int(time.monotonic() - start)} s {check.__name__} {result[0] if check is good else item}", flush=True)
        return result

    bad = 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        checks = [pool.submit(timed, good, n) for n in sorted(names, key=lambda n: n not in SLOW)]
        # With names, the wrong versions of these harnesses.
        checks += [pool.submit(timed, wrong, i) for i in wrong_of(controls, names) if not args.long]
        for check in checks:
            what, problem = check.result()
            if problem is not None:
                bad += 1
                print(f"FAIL {what}: {problem}")
    print(f"{len(names)} harnesses, {len(checks) - len(names)} wrong versions, {bad} failed")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
