#!/usr/bin/env python3
"""Check shipped code with Kani, whether or not Verus also checks it.

usage: bounded.py --arch aarch64|x86_64 --kani DIR --vstd DIR --out DIR [--jobs N] [--long | HARNESS ...]

A harness is in verification/bounded and is part of its unit in a build with
cfg(kani) only. Kani checks every value of the inputs within the harness's
loop and size bounds. Native threads and assembly are outside this scope.
DIR of --vstd is the source of vstd at the pinned Verus commit; its macro removes the
contracts. Each wrong version in ROWS must fail.
"""
import argparse
import concurrent.futures as futures
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "tools"))
import crates  # noqa: E402
from mutation_anchor import unique_anchor  # noqa: E402
VERSION = "0.69.0"
HARNESSES = {
    "aio": "answers",
    "velc-alloc": "pool::keeps_blocks_apart pool::trims_only_an_idle_slab pool::production_row pool::drawer_limits",
    "avl": "repair_any_node insert_into_any_tree delete_from_any_tree",
    "dirfd": "io::all io::third_descriptor",
    "ipc": "all semaphores",
    "event": "all size",
    "execpath": "all",
    "filexfer": "all",
    "fsmeta": "all",
    "fsstat": "native",
    "identity": "all",
    "inotify": "all",
    "linux": "linux::all linux::protect linux::unmap linux::mappings linux::control linux::polling linux::duplicate_closed_on_exec linux::owner",
    "mb": "multibyte::read_character multibyte::write_character multibyte::read_utf16 multibyte::write_utf16",
    "memadvice": "all advice",
    "net_unit": "all new_socket accept_with_flags",
    "velc-c": "thread_setters thread_getters word_attributes word_getters all float_parts double_parts stdlib::seeds stdlib::numbers48 stdlib::numbers",
    "posix": "all rename_with_flags adjusted_clock waiting file_times",
    "posixmq": "all",
    "postimer": "all",
    "process": "all",
    "procfd": "all priority_from_kernel",
    "quad": "compare negate from_double from_float to_double to_float from_integer to_integer add_special "
            "floor ceil trunc round modf rint nearbyint frexp to_long round_to_long next next_double next_float exponent "
            "exponent_as_number parts kind_and_sign largest_and_smallest",
    "velc-base": "buffer::grow_from_nothing buffer::grow_a_block buffer::shrink buffer::filled",
    "rt": "all closing second_descriptor write_at",
    "scan": "scanner::window scanner::decimal_field",
    "search": "queue_links linear_search table_of_any_keys table_grows",
    "spawn": "attributes",
    "strtod": "scaled::quarters",
    "sysadmin": "all secure",
    "tmpfile": "file_or_directory",
    "termios": "all attributes speeds",
    "thread_meta": "all constants",
    "thread_sync_extra": "spin",
    "vector": "all write_at with_flags",
    "wait": "queue_keeps_the_order",
    "wctype": "locales",
    "xattr": "all",
}
# These need 2 to 20 minutes each and run only if they are named.
LONG = {"quad": "add_far add_apart add_near scale"}
# This allowlist is also the proof map's source of x86-64 attribution.
X86 = {
    "aio": "answers",
    "velc-alloc": HARNESSES["velc-alloc"],
    "avl": HARNESSES["avl"],
    "dirfd": HARNESSES["dirfd"],
    "event": "all size fallbacks",
    "execpath": "all",
    "filexfer": "all",
    "fsmeta": "all",
    "fsstat": "native",
    "identity": "all",
    "inotify": "all fallbacks",
    "ipc": HARNESSES["ipc"],
    "linux": HARNESSES["linux"],
    "mb": HARNESSES["mb"],
    "memadvice": HARNESSES["memadvice"],
    "net_unit": HARNESSES["net_unit"],
    "posix": HARNESSES["posix"],
    "posixmq": "all",
    "postimer": "all",
    "process": "all",
    "procfd": HARNESSES["procfd"],
    "velc-c": "thread_setters thread_getters word_attributes word_getters all float_parts double_parts stdlib::seeds stdlib::numbers",
    "velc-base": HARNESSES["velc-base"],
    "rt": HARNESSES["rt"],
    "scan": HARNESSES["scan"],
    "search": HARNESSES["search"],
    "spawn": "attributes",
    "strtod": "scaled::quarters",
    "sysadmin": HARNESSES["sysadmin"],
    "termios": HARNESSES["termios"],
    "tmpfile": "file_or_directory",
    "thread_meta": HARNESSES["thread_meta"],
    "thread_sync_extra": "spin",
    "vector": HARNESSES["vector"],
    "wait": "queue_keeps_the_order",
    "wctype": "locales",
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
    "aio": {"answers": "aio_error aio_return"},
    "event": {"size": "epoll_create"},
    "fsstat": {"native": "stat_native fstat_native"},
    "linux": {"linux::unmap": "__munmap", "linux::protect": "__mprotect", "linux::mappings": "__mmap __velc_mremap",
              "linux::polling": "poll"},
    "velc-c": {
        "float_parts": "crealf cimagf conjf cprojf", "double_parts": "creal cimag conj cproj",
        "stdlib::seeds": "srand48 seed48 lcong48", "stdlib::numbers": "rand srand rand_r",
        "stdlib::numbers48": "erand48 drand48 nrand48 lrand48 jrand48 mrand48",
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
    "posix": {"rename_with_flags": "renameat2", "adjusted_clock": "clock_adjtime"},
    "quad": {"parts": "creall cimagl conjl cprojl"},
    "spawn": {"attributes": "posix_spawnattr_init posix_spawnattr_destroy posix_spawnattr_setflags posix_spawnattr_getflags "
                            "posix_spawnattr_setpgroup posix_spawnattr_getpgroup posix_spawnattr_setsigdefault "
                            "posix_spawnattr_getsigdefault posix_spawnattr_setsigmask posix_spawnattr_getsigmask "
                            "posix_spawnattr_getschedpolicy posix_spawnattr_setschedpolicy "
                            "posix_spawnattr_getschedparam posix_spawnattr_setschedparam"},
    "sysadmin": {"secure": "issetugid"},
    "termios": {"attributes": "tcgetattr tcsetattr", "speeds": "cfsetospeed cfsetispeed cfsetspeed cfgetospeed cfgetispeed cfmakeraw"},
    "thread_meta": {"constants": "pthread_getconcurrency pthread_setconcurrency pthread_mutex_getprioceiling "
                                 "pthread_mutex_setprioceiling sched_getparam sched_getscheduler sched_setparam "
                                 "sched_setscheduler"},
    "thread_sync_extra": {"spin": "pthread_spin_init pthread_spin_destroy"},
}
# Assumptions of these harnesses that leave out nothing for the functions of COMPLETE.
HARMLESS = {
    ("velc-c", "word_attributes"): "about the answer of the kernel, which only setrobust and setprotocol ask for",
    ("velc-c", "stdlib::numbers48"): "what Verus proves of `advance48`",
    ("thread_sync_extra", "spin"): "about trylock and lock only",
}
SHORT = "the kernel answers an int or an error, and at most four calls"
BEHIND = "the function behind the entry, not the entry itself"
# Exported functions that harnesses check with a limit, and the limit.
LIMITED = {
    "dirfd": {"__dup3": f"different descriptors; {SHORT}"},
    "ipc": {"semget": SHORT},
    "linux": {"__velc_fcntl": SHORT},
    "mb": {"mbrtowc": "at most five bytes and the states that the start of a character leaves",
           "mbrtoc16": "at most five bytes and the states that the start of a character leaves",
           "wcrtomb": "no null pointer", "c16rtomb": "the states that a call leaves"},
    "memadvice": {n: "the kernel answers zero or an error" for n in ("posix_madvise", "mlock2")},
    "net_unit": {n: SHORT for n in ("socket", "accept4")},
    "velc-c": {n: "the kernel answers zero or an error" for n in ("pthread_mutexattr_setrobust", "pthread_mutexattr_setprotocol")},
    "posix": {n: SHORT for n in ("__clock_nanosleep", "nanosleep", "utimensat")},
    "procfd": {"getpriority": "the kernel answers 1 to 40 or an error"},
    "quad": {**{n: BEHIND for n in "floorl ceill truncl modfl roundl rintl nearbyintl frexpl ilogbl scalbnl ldexpl nextafterl "
                "nexttowardl logbl nexttoward nexttowardf fmaxl fminl copysignl fabsl __fpclassifyl __signbitl".split()},
             **{n: f"no NaN; {BEHIND}" for n in ("lrintl", "llrintl", "llroundl")}, "lroundl": "no NaN", "nanl": "a null pointer"},
    "rt": {n: SHORT for n in ("close", "dup2", "pwrite")},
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
}
# Unit, file, right, wrong, harness that must fail.
ROWS = [
    ("aio", "standalone.rs", "visible_status(field.load(Acquire))", "field.load(Acquire)", "answers"),
    ("velc-alloc", "pool.rs", "self.base = ptr::null_mut();\n        }", "}", "pool::trims_only_an_idle_slab"),
    ("velc-alloc", "pool.rs", "base.with_addr(base.addr() + place.data)", "base.with_addr(base.addr() + place.data + 16)",
     "pool::keeps_blocks_apart"),
    ("velc-alloc", "pool_logic.rs", "self.recycled = last;", "", "pool::keeps_blocks_apart"),
    ("velc-alloc", "pool.rs", "let layout = &layouts[index];\n        let Ok", "let layout = &layouts[index + 1];\n        let Ok", "pool::production_row"),
    ("velc-alloc", "pool_logic.rs", "3=>32,_=>4", "3=>32,_=>5", "pool::drawer_limits"),
    ("velc-alloc", "pool_logic.rs", "\n if depth>=8 && step<8 {(lane+step)%8}", "\n if depth>=8 && step<8 {lane}", "pool::drawer_limits"),
    ("avl", "standalone.rs", "set_child(y, o, tree::child(z, d,", "set_child(y, o, tree::child(z, o,", "repair_any_node"),
    ("avl", "standalone.rs", "nr != prior", "nr > prior", "repair_any_node"),
    ("avl", "standalone.rs", "(parent, changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree)), ", "(parent, changed, ", "delete_from_any_tree"),
    ("velc-c", "../../velc-math/src/complex.rs", "decode_binary32(flip32(encode_binary32(a.im)))", "a.im", "float_parts"),
    ("dirfd", "io.rs", "ret(raw(109, pid as usize, pgid as usize, 0, 0))", "ret(raw(109, pgid as usize, pid as usize, 0, 0))",
     "io::all"),
    ("event", "standalone.rs", "if valid_size(n)", "if n >= 0", "size"),
    ("filexfer", "standalone.rs", "alloc_args(fd, 0, b, n), true", "alloc_args(fd, 0, b, n), false", "all"),
    ("fsstat", "standalone.rs", "unsafe { out.write(ZERO) };\n    ret(raw(138", "ret(raw(138", "native"),
    ("ipc", "standalone.rs", "ret(raw(67, p as usize", "ret(raw(68, p as usize", "all"),
    ("linux", "linux.rs", "let check = checks::mmap_validate(n, off);", "let check = checks::mmap_validate(n, 0);", "linux::mappings"),
    ("linux", "checks.rs", "let last = addr.wrapping_add(n).wrapping_add(page - 1);", "let last = addr.wrapping_add(n).wrapping_add(page);",
     "linux::protect"),
    ("linux", "linux.rs", "ret(point(7, fds as usize, n, timeout as usize", "ret(point(7, fds as usize, n, timeout.max(0) as usize", "linux::polling"),
    ("linux", "linux.rs", "if cmd == F_SETLKW {", "if cmd == F_SETLKW - 1 {", "linux::control"),
    ("mb", "lib.rs", "*word=pack(p);", "*word=pack(Pending{class:0,..p});", "multibyte::read_character"),
    ("mb", "lib.rs", "*word=0;\n    (i,p.v)", "(i,p.v)", "multibyte::read_character"),
    ("mb", "uchar.rs", "*w=lo;", "", "multibyte::read_utf16"),
    ("net_unit", "sockets.rs", "accept = point 43", "accept = raw 43", "all"),
    ("velc-c", "pthread.rs", "    ptr_mut_write(size, Tracked(p), value);\n    result\n", "    result\n", "thread_getters"),
    ("velc-c", "pthread.rs", "set_int_attr(a, IntAttr::Detach, n)", "set_int_attr(a, IntAttr::Inherit, n)",
     "thread_setters"),
    ("velc-c", "pthread.rs", "update_word(a, WordAttr::Kind, n, 0)", "update_word(a, WordAttr::Kind, n & 1, 0)",
     "word_attributes"),
    ("posix", "posix.rs", "(old_fd, old, new_fd, new);", "(new_fd, old, old_fd, new);", "all"),
    ("posixmq", "standalone.rs", "mq_timedsend(fd, msg, len, prio, core::ptr::null())", "mq_timedsend(fd, msg, len, 0, core::ptr::null())", "all"),
    ("process", "standalone.rs", "ret(raw(\n        61,\n        pid_arg(pid) as usize,\n        status as usize,\n        options as usize,\n        usage as usize,\n        0,\n    ))",
     "ret(point(\n        61,\n        pid_arg(pid) as usize,\n        status as usize,\n        options as usize,\n        usage as usize,\n        0,\n        0,\n    ))",
     "all"),
    ("quad", "basic.rs", "rest == half && odd,", "rest == half && !odd,", "rint"),
    ("quad", "basic.rs", "current(x, 0)", "current(x, INEXACT)", "nearbyint"),
    ("quad", "basic.rs", "integral(x, INEXACT, |_, _, _| x.sign())", "integral(x, INEXACT, |_, _, _| !x.sign())", "floor"),
    ("quad", "basic.rs", "|rest, half, _| rest >= half", "|rest, half, _| rest > half", "round"),
    ("quad", "basic.rs", "let shift = rest.leading_zeros() - 15;", "let shift = rest.leading_zeros() - 14;", "modf"),
    ("quad", "basic.rs", "0 if x == Q::ZERO => (x, Some(0)),", "0 if x == Q::ZERO => (x, None),", "frexp"),
    ("quad", "basic.rs", "return x + x;\n    }\n    if r.exp() == 0 {", "return r;\n    }\n    if r.exp() == 0 {", "next"),
    ("quad", "basic.rs", "u64::from(y.sign()) << 63 | 1", "u64::from(wide.sign()) << 63 | 1", "next_double"),
    ("quad", "basic.rs", "u32::from(y.sign()) << 31 | 1", "1", "next_float"),
    ("quad", "basic.rs", "return if x.sign() { y } else { x };", "return x;", "largest_and_smallest"),
    ("quad", "basic.rs", "return -Q::INFINITY;", "return Q::INFINITY;", "exponent_as_number"),
    ("quad", "soft.rs", "BIAS + 62 - shift as i32", "BIAS + 63 - shift as i32", "from_integer"),
    ("quad", "soft.rs", "negative && whole == limit", "negative && whole > limit", "to_integer"),
    ("quad", "soft.rs", "x.is_infinite() && y.is_infinite() && x.0 != y.0", "x.is_infinite() && y.is_infinite() && x.0 == y.0",
     "add_special"),
    ("quad", "soft.rs", "round_pack(self.sign(), e - BIAS + bias, m", "round_pack(self.sign(), e - BIAS + bias + 1, m", "to_double"),
    ("quad", "soft.rs", "if v.sign() { -magnitude }", "if v.sign() { magnitude }", "compare"),
    ("velc-base", "buffer.rs", "if need <= self.cap {", "if need <= self.cap + 1 {", "buffer::grow_a_block"),
    ("velc-base", "block.rs", "new * size_of::<T>()", "new", "buffer::grow_from_nothing"),
    ("velc-base", "buffer.rs", "if self.cap != 0 {", "if self.len != 0 {", "buffer::shrink"),
    ("velc-base", "block.rs", "let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };\n    *data = moved;\n    *cap = new;",
     "*cap = new;\n    let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };\n    *data = moved;", "buffer::grow_a_block"),
    ("search", "standalone.rs", "ptr_mut_ref(next, Tracked(nodes.tracked_borrow_mut(next))).prev = item;", "", "queue_links"),
    ("search", "table.rs", "enter(Ghost(to), Ghost(new), at, e, Ghost(x.text), Ghost(n), Ghost(i), Tracked(&mut *slots));", "", "table_grows"),
    ("search", "standalone.rs", "n.write(count + 1);", "", "linear_search"),
    ("spawn", "standalone.rs", "a.pgroup = g", "a.flags = g", "attributes"),
    ("sysadmin", "standalone.rs", "umount2 = Umount -> i32, (dir: *const c_char, flags: i32), [dir.expose_provenance(), word(flags)]",
     "umount2 = Umount -> i32, (dir: *const c_char, flags: i32), [dir.expose_provenance(), flags as u32 as usize]", "all"),
    ("termios", "standalone.rs", "Tracked(cc), [0, 1]", "Tracked(cc), [0, 0]", "speeds"),
    ("termios", "standalone.rs", "set_speed(p, s, 0)", "set_speed(p, s, 1)", "speeds"),
    ("termios", "standalone.rs", "return fail(22);\n    };\n    unsafe { c.write(next) };", "return -1;\n    };\n    unsafe { c.write(next) };", "speeds"),
    ("vector", "vector.rs", "readv=19;writev=20;", "readv=20;writev=19;", "all"),
    ("vector", "vector.rs", "ret(raw(\n        20,", "ret(point(\n        20,", "all"),
    ("scan", "lib.rs", "self.used -= 1;", "self.used = 0;", "scanner::window"),
    ("scan", "item.rs", "self.source.consume(i);", "self.source.consume(i - 1);", "scanner::decimal_field"),
    ("wait", "queue.rs", "Links { prev: last, next", "Links { prev: core::ptr::null_mut(), next", "queue_keeps_the_order"),
    ("wait", "queue.rs", "set_prev(next, prev,", "set_prev(next, node,", "queue_keeps_the_order"),
    ("xattr", "standalone.rs", "Address::NoFollow=>1,", "Address::NoFollow=>2,", "all"),
    ("velc-c", "../../velc-os/src/rng.rs", "STATE.store(next, Ordering::Relaxed);", "", "stdlib::numbers"),
    ("velc-c", "../../velc-os/src/rng.rs", "compare_exchange_weak(state, next,", "compare_exchange_weak(state, state,", "stdlib::numbers"),
    ("velc-c", "../../velc-os/src/rng.rs", "x / 0x10000;", "x / 0x20000;", "stdlib::numbers48"),
    ("velc-c", "../../velc-os/src/rng.rs", "old.write(g.read());", "", "stdlib::seeds"),
    ("rt", "lib.rs", "if failed(flags) || flags & 0x400 != 0", "if failed(flags)", "write_at"),
    ("rt", "lib.rs", "if offset == -1 { -2 } else { offset }", "offset", "write_at"),
    ("rt", "lib.rs", "while r == 0usize.wrapping_sub(EBUSY)", "while r == 0usize.wrapping_sub(EINVAL)", "second_descriptor"),
    ("net_unit", "sockets.rs", "if !checks::only_flags(flags) {\n        return errno(checks::EINVAL) as c_int;\n    }", "", "accept_with_flags"),
    ("tmpfile", "standalone.rs", "raw(84, p as usize, 0, 0)", "raw(87, p as usize, 0, 0)", "file_or_directory"),
    ("procfd", "standalone.rs", "if r < 0 { r } else { priority(r) }", "priority(r)", "priority_from_kernel"),
    ("strtod", "scaled.rs", "let carried = kept >> bits;", "let carried = 0u128;", "scaled::quarters"),
    ("vector", "vector.rs", "Dispatch::Position => ret(positional(296, fd, iov, count, offset, 0))",
     "Dispatch::Position => unsafe { pwritev(fd, iov, count, offset) }", "with_flags"),
]
# Extra controls for the x86-64 rollout, without changing the AArch64 suite.
X86_ROWS = [
    ("avl", "standalone.rs", "ptr_mut_write(slot, Tracked(&mut *cell), p);", "", "insert_into_any_tree"),
    ("mb", "lib.rs", "unsafe { send(d, c, mode()) }", "unsafe { send(d, c ^ 1, mode()) }", "multibyte::write_character"),
    ("mb", "uchar.rs", "*w = 0;\n                return err();", "return err();", "multibyte::write_utf16"),
    ("velc-base", "buffer.rs", "buf.len = len;", "buf.len = len.saturating_sub(1);", "buffer::filled"),
    ("velc-c", "pthread.rs", "decode_mutex_type(*a)", "decode_mutex_type(*a ^ 1)", "word_getters"),
    ("velc-c", "../../velc-math/src/complex.rs", "decode_binary64(flip64(encode_binary64(a.im)))", "a.im", "double_parts"),
    ("search", "table.rs", "let r = find(item, lent, new, t,", "let r = find(item, lent, false, t,", "table_of_any_keys"),
    ("thread_sync_extra", "standalone.rs", "ptr_mut_write(p, Tracked(slot), 0);", "ptr_mut_write(p, Tracked(slot), 16);", "spin"),
    ("wctype", "standalone.rs", "ensures r == class_answer(c, 1), { iswalnum(c) }", "ensures r == class_answer(c, 1), { iswalpha(c) }", "locales"),
    ("execpath", "standalone.rs", "ret(raw(98, who as usize, usage as usize, 0, 0))", "ret(raw(98, 0, usage as usize, 0, 0))", "all"),
    ("dirfd", "io.rs", "duplicate(33, old, new, 0)", "duplicate(33, new, old, 0)", "io::third_descriptor"),
    ("event", "standalone.rs", "ctl_id(0),", "ctl_id(1),", "all"),
    ("event", "standalone.rs", "r = point(232, args);", "r = point(281, args);", "fallbacks"),
    ("inotify", "standalone.rs", "raw(Op::Remove, word(fd), word(wd), 0)", "raw(Op::Add, word(fd), word(wd), 0)", "all"),
    ("inotify", "standalone.rs", "retry(r, flags) {", "retry(r, 0) {", "fallbacks"),
    ("linux", "linux.rs", "ret(point(34, 0, 0, 0, 0, 0, 0))", "ret(call(34, 0, 0, 0))", "linux::all"),
    ("linux", "linux.rs", "ret(call(11, addr as usize, n, 0))", "ret(call(11, addr as usize, n ^ 1, 0))", "linux::unmap"),
    ("linux", "linux.rs", "let probe = call(72, d, F_DUPFD_CLOEXEC as usize, 0);",
     "let probe = call(72, d, F_DUPFD_CLOEXEC as usize, arg);", "linux::duplicate_closed_on_exec"),
    ("linux", "linux.rs", "if owner.kind == 2 {", "if owner.kind == 1 {", "linux::owner"),
    ("rt", "lib.rs", "point(0, fd as usize, buf as usize, len, 0, 0, 0)",
     "point(0, fd as usize, buf as usize, len ^ 1, 0, 0, 0)", "all"),
    ("rt", "lib.rs", "closed(unsafe { point(3, fd as usize, 0, 0, 0, 0, 0) })",
     "wrap(unsafe { point(3, fd as usize, 0, 0, 0, 0, 0) }) as c_int", "closing"),
    ("velc-c", "../../velc-thread/src/mask.rs", "sys(62, pid as usize, sig as usize, 0, 0)",
     "sys(62, sig as usize, pid as usize, 0, 0)", "all"),
    ("fsmeta", "fsmeta.rs", "path_chown(ChownCall::Follow, path, uid, gid)",
     "path_chown(ChownCall::NoFollow, path, uid, gid)", "all"),
    ("ipc", "standalone.rs", "if !sem_count(n) {", "if !sem_count(0) {", "semaphores"),
    ("termios", "standalone.rs", "ret(ioc(fd, 0x540a, a as usize))", "ret(ioc(fd, 0x540b, a as usize))", "all"),
    ("termios", "standalone.rs", "Some(0x5402+action as usize)", "Some(0x5403+action as usize)", "attributes"),
    ("identity", "standalone.rs", "read_res_ids(ReadId::Group, real_out, effective, saved)",
     "read_res_ids(ReadId::User, real_out, effective, saved)", "all"),
    ("memadvice", "standalone.rs", "call(Op::Lock, p as usize, n, 0, false)", "call(Op::Unlock, p as usize, n, 0, false)", "all"),
    ("memadvice", "standalone.rs", "if !advise_kernel(a) {", "if !advise_kernel(0) {", "advice"),
    ("net_unit", "sockets.rs", "if checks::socket_fallback(r, kind) {", "if checks::socket_fallback(r, 0) {", "new_socket"),
    ("vector", "vector.rs", "positional(328, fd, iov, count, offset, checks::RWF_NOAPPEND)",
     "positional(328, fd, iov, count, offset, 0)", "write_at"),
    ("postimer", "standalone.rs", "syscall(100, out as usize, 0, 0, 0)", "syscall(100, 0, 0, 0, 0)", "all"),
    ("posix", "checks.rs", "(if flags==0{264}else{316},", "(if flags==0{316}else{264},", "rename_with_flags"),
    ("posix", "posix.rs", "sys4(nr, first, second, 0, 0)", "sys4(nr, first ^ 1, second, 0, 0)", "adjusted_clock"),
    ("posix", "posix.rs", "checks::raw_errno(raw_sleep(clock, flags, req, rem))",
     "checks::raw_errno(raw_sleep(clock, flags ^ 1, req, rem))", "waiting"),
    ("posix", "posix.rs", "usec: checks::micros(t.nsec),", "usec: t.nsec,", "file_times"),
    ("procfd", "standalone.rs", "raw(73, fd as usize, op as usize, 0)", "raw(73, op as usize, fd as usize, 0)", "all"),
    ("sysadmin", "standalone.rs", "auxv::find(23).0 != 0 || auxv::find(11).0 != auxv::find(12).0", "auxv::find(11).0 != auxv::find(12).0", "secure"),
    ("thread_meta", "standalone.rs", "sched_status(raw(sched_number(SchedCall::Yield), [0; 6]))",
     "sched_status(raw(sched_number(SchedCall::Min), [0; 6]))", "all"),
    ("thread_meta", "reference_disposition.rs", "concurrency_result(value)", "concurrency_result(0)", "constants"),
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
    path = ROOT / f"verification/bounded/{unit}.rs"
    if not path.exists():
        return {}
    text = path.read_text()
    if unit == "velc-c":
        text += path.with_name("rng.rs").read_text()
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
    elif unit == "velc-c" and enabled(arch, unit, "word_attributes"):
        found.update(LIMITED[unit])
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
    run = subprocess.run([f"{kani}/bin/cargo-kani", "kani", "-Z", "stubbing", "-Z", "unstable-options",
                          "--ignore-global-asm", "--exact", "--harness", path],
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


def check_anchors():
    for unit, file, right, _, harness in ROWS + X86_ROWS:
        source = wrong_source(ROOT, unit, file)
        try:
            unique_anchor(source.read_text(), right)
        except (OSError, ValueError) as error:
            raise SystemExit(f"{unit}::{harness} {file}: stale bounded row: {error}") from None


def assertion_refused(log, unit):
    """Only Rust assertions in this harness or its syscall oracle count."""
    files = {unit, {"velc-alloc": "alloc", "velc-base": "buffer", "velc-c": "rng"}.get(unit), "calls"}
    for failed in re.split(r"^Failed Checks: ", log, flags=re.M)[1:]:
        description, _, location = failed.partition('\n File: "')
        if (description == "assertion failed" or description.startswith("assertion failed: ")) and (
            description != "assertion failed: COUNT < MOST"
        ):
            file = re.match(r'[^"\n]*verification/bounded/([^/"\n]+)\.rs",', location)
            if file and file[1] in files:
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
    for arch, rows in (("aarch64", ROWS), ("x86_64", X86_ROWS)):
        for unit, _, _, _, harness in rows:
            if not enabled(arch, unit, harness):
                raise SystemExit(f"wrong version has no default harness on {arch}: {unit}::{harness}")
    controls = ROWS + (X86_ROWS if args.arch == "x86_64" else [])
    if missing := {f"{unit}::{h}" for unit, hs in X86.items() for h in hs.split()} - {
        f"{unit}::{h}" for unit, _, _, _, h in ROWS + X86_ROWS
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
    if not names:
        cli.error(f"no harnesses selected for {args.arch}")

    def good(name):
        unit, harness = name.split("::", 1)
        place = out / name.replace("::", "-")
        crate(place, ROOT / "crates", unit, vstd)
        code, log = command(kani, place, out / "target", harness)
        (place / "log").write_text(log)
        done = "Complete - 1 successfully verified harnesses, 0 failures, 1 total." in log
        return name, None if code == 0 and done else log[-1500:]

    def wrong(at):
        unit, file, right, bad, harness = row = controls[at]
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
        crate(place, place / "crates", unit, vstd)
        # A changed dependency has the same package name as the original. Cargo can
        # reuse the original artifact when the copied sources have older timestamps.
        target = place / "target" if ".." in pathlib.Path(file).parts else out / "target"
        code, log = command(kani, place, target, harness)
        (place / "log").write_text(log)
        failed = re.search(r"Status: FAILURE", log) and "0 successfully verified harnesses, 1 failures" in log
        if args.arch == "x86_64":
            failed = failed and assertion_refused(log, unit)
        return row, None if code > 0 and failed else "wrong version did not fail as expected: " + log[-1000:]

    bad = 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        checks = [pool.submit(good, n) for n in names]
        # With names, the wrong versions of these harnesses.
        checks += [pool.submit(wrong, i) for i, row in enumerate(controls) if not args.long and f"{row[0]}::{row[4]}" in names]
        for check in checks:
            what, problem = check.result()
            if problem is not None:
                bad += 1
                print(f"FAIL {what}: {problem}")
    print(f"{len(names)} harnesses, {len(checks) - len(names)} wrong versions, {bad} failed")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
