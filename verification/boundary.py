#!/usr/bin/env python3
"""Fail closed on changes to the reviewed core, assumptions and build profile.

This is a review tripwire. It is intentionally not a Rust parser or a
cryptographic signature. Byte hashes, not imperfect source pattern matching,
bind the entire source of each trusted operation and every release path.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
PIN = ROOT / "verification/reviewed.json"
EXPECTED_LINKER_ATTRS = {
    "crates/velc-wctype/src/standalone.rs": (
        "wctype wctrans __wctype_l __wctrans_l iswctype __iswctype_l "
        "iswalnum iswalpha iswblank iswcntrl iswdigit iswgraph iswlower iswprint iswpunct iswspace iswupper iswxdigit "
        "__iswalnum_l __iswalpha_l __iswblank_l __iswcntrl_l __iswdigit_l __iswgraph_l __iswlower_l "
        "__iswprint_l __iswpunct_l __iswspace_l __iswupper_l __iswxdigit_l "
        "towlower towupper towctrans __towlower_l __towupper_l __towctrans_l"),
    "crates/velc-c/src/stdlib.rs": "getsubopt rand rand_r srand",
    "crates/velc-mntent/src/standalone.rs": "hasmntopt",
    "crates/velc-search/src/standalone.rs": "insque remque",
    "crates/velc-avl/src/standalone.rs": "tsearch",
    "crates/velc-makeshim/src/standalone.rs": "ctermid",
    "crates/velc-dirfd/src/directory.rs": "dirfd telldir",
    "crates/velc-spawn/src/standalone.rs": (
        "posix_spawnattr_init posix_spawnattr_destroy posix_spawnattr_setflags posix_spawnattr_getflags "
        "posix_spawnattr_setpgroup posix_spawnattr_getpgroup posix_spawnattr_setsigdefault posix_spawnattr_getsigdefault "
        "posix_spawnattr_setsigmask posix_spawnattr_getsigmask posix_spawnattr_getschedparam posix_spawnattr_setschedparam "
        "posix_spawnattr_getschedpolicy posix_spawnattr_setschedpolicy posix_spawn_file_actions_init"),
    "crates/velc-netdb/src/reference_empty.rs": "sethostent endhostent gethostent getnetent getnetbyaddr getnetbyname setservent endservent getservent",
    "crates/velc-netdb/src/res_state.rs": "res_init",
    "crates/velc-accounts/src/reference_empty.rs": "gethostid lckpwdf ulckpwdf setspent endspent getspent",
    "crates/velc-accounts/src/utmp.rs": "endutxent setutxent getutxent getutxid getutxline pututxline updwtmpx",
    "crates/velc-civil/src/standalone.rs": "__month_to_secs __year_to_secs __velc_tm_seconds __gmtime_r timegm",
    "crates/velc-net_unit/src/wire.rs": "ns_get16 ns_get32 ns_put16 ns_put32",
    "crates/velc-c/src/complex.rs": "crealf creal cimagf cimag conj conjf cproj cprojf",
    "crates/velc-math/src/selection_aarch64.rs": "fmax fmaxf fmin fminf",
    "crates/velc-math/src/rounding.rs": "lrint lrintf llrint llrintf",
    "crates/velc-math/src/rounding_aarch64.rs": "lrint lrintf llrint llrintf lround lroundf llround llroundf",
    "crates/velc-net_unit/src/ip.rs": "htons ntohs htonl ntohl",
    "crates/velc-net_unit/src/legacy.rs": "inet_makeaddr inet_lnaof inet_netof",
    "crates/velc-net_unit/src/ether.rs": "ether_line ether_ntohost ether_hostton",
    "crates/velc-alloc/src/allocator.rs": "malloc free realloc malloc_usable_size",
    "crates/velc-c/src/errno.rs": "__errno_location",
    "crates/velc-rt/src/lib.rs": "__cxa_finalize",
    "crates/velc-c/src/fcntl.rs": "__velc_open_plain",
    "crates/velc-random/src/standalone.rs": "initstate random setstate srandom",
    "crates/velc-regex/src/standalone.rs": "regfree",
    "crates/velc-string/src/width.rs": "wcwidth wcswidth",
    "crates/velc-string/src/lib.rs": "strlen strnlen strcmp strncmp strchr strchrnul strrchr strcpy stpcpy strncpy stpncpy strcat strncat strspn strcspn strpbrk",
    "crates/velc-string/src/compatibility.rs": "index rindex strcoll strcoll_l strxfrm strxfrm_l strverscmp",
    "crates/velc-string/src/extended.rs": "memmem strcasestr strstr strlcpy strlcat strtok_r strsep",
    "crates/velc-string/src/wide.rs": "wcslen wcscmp wcsncmp wcschr wcsrchr wcsnlen wcscoll wcscoll_l wcsxfrm wcsxfrm_l",
    "crates/velc-mem/src/extra.rs": "memchr memrchr",
    "crates/velc-sort/src/lib.rs": "bsearch qsort __qsort_r",
    "crates/velc-c/src/wchar.rs": "wmemchr wmemcmp",
    "crates/velc-c/src/fenv_x86_entry.rs": "fesetenv",
    "crates/velc-cpuclock/src/standalone.rs": "difftime",
    "crates/velc-c/src/math.rs": "nan nanf scalbn scalbnf ldexp ldexpf scalbln scalblnf",
    "crates/velc-math/src/decomp.rs": "modf modff frexp frexpf nextafter nextafterf logb logbf",
    "crates/velc-math/src/core.rs": "fabs copysign __signbit finite __fpclassify fabsf copysignf __signbitf finitef __fpclassifyf",
    "crates/velc-c/src/pthread.rs": ("pthread_attr_destroy pthread_mutexattr_destroy pthread_condattr_destroy pthread_barrierattr_destroy pthread_rwlockattr_destroy pthread_rwlock_destroy "
                                     "pthread_attr_setguardsize pthread_attr_setscope pthread_mutexattr_settype pthread_mutexattr_setpshared "
                                     "pthread_condattr_setclock pthread_condattr_setpshared pthread_barrierattr_setpshared "
                                     "pthread_attr_setdetachstate pthread_attr_setinheritsched pthread_attr_setschedpolicy pthread_attr_setschedparam "
                                     "pthread_attr_setstack pthread_attr_setstacksize pthread_rwlockattr_setpshared "
                                     "pthread_attr_getdetachstate pthread_attr_getguardsize pthread_attr_getinheritsched pthread_attr_getschedparam "
                                     "pthread_attr_getschedpolicy pthread_attr_getscope pthread_attr_getstack pthread_attr_getstacksize "
                                     "pthread_mutexattr_gettype pthread_mutexattr_getrobust pthread_mutexattr_getprotocol pthread_mutexattr_getpshared "
                                     "pthread_condattr_getclock pthread_condattr_getpshared pthread_barrierattr_getpshared pthread_rwlockattr_getpshared "
                                     "pthread_attr_init pthread_getattr_default_np pthread_mutexattr_init pthread_condattr_init pthread_barrierattr_init pthread_rwlockattr_init"),
    "crates/velc-confquery/src/standalone.rs": "getpagesize pathconf fpathconf confstr",
    "crates/velc-sysadmin/src/standalone.rs": "issetugid",
    "crates/velc-thread_meta/src/reference_disposition.rs": "pthread_getconcurrency pthread_setconcurrency pthread_mutex_getprioceiling pthread_mutex_setprioceiling",
    "crates/velc-thread_meta/src/standalone.rs": "pthread_getcpuclockid __sched_cpucount",
    "crates/velc-wait/src/c11.rs": "mtx_destroy cnd_destroy mtx_init mtx_unlock",
    "crates/velc-wait/src/standalone.rs": "pthread_mutex_destroy pthread_mutex_init __pthread_mutex_unlock",
    "crates/velc-c/src/signal.rs": "__libc_current_sigrtmin __libc_current_sigrtmax",
    "crates/velc-c/src/setjmp.rs": "__sigsetjmp_tail longjmp",
    "crates/velc-sem/src/standalone.rs": "sem_init sem_destroy sem_post sem_trywait sem_getvalue sem_timedwait sem_wait",
    "crates/velc-stdio/src/stdio.rs": "vsnprintf vsprintf",
    "crates/velc-stdio/src/stdio_ext.rs": "__fsetlocking __freadable __fwritable __flbf __fbufsize __fpending __freadahead __freading __fwriting __freadptr __freadptrinc __fseterr __fpurge setlinebuf setbuffer",
    "crates/velc-textdomain/src/standalone.rs": "__gettextdomain textdomain",
    "crates/velc-stdio/src/stream_lock.rs": "contended enter kernel_tid leave",
    "crates/velc-stdio/src/streams.rs": "__fmodeflags setvbuf setbuf __velc_raw_fwrite __velc_raw_fputs __velc_raw_fputc __velc_raw_putc __velc_raw_fgetc fputc putc fgetc getc getc_unlocked __overflow",
    "crates/velc-thread_unit/src/standalone.rs": "__velc_equal __velc_self",
    "crates/velc-aio/src/standalone.rs": "aio_error aio_return",
    "crates/velc-thread_sync_extra/src/standalone.rs": "__pthread_once pthread_barrier_init pthread_barrier_wait pthread_barrier_destroy pthread_spin_init pthread_spin_destroy pthread_spin_lock pthread_spin_trylock pthread_spin_unlock",
    "crates/velc-cryptmd5/src/legacy.rs": "__crypt_md5",
    "crates/velc-cryptsha256/src/standalone.rs": "__crypt_sha256",
    "crates/velc-cryptsha512/src/standalone.rs": "__crypt_sha512",
    "crates/velc-crypt/src/standalone.rs": "__crypt_r crypt",
    "crates/velc-crypt/src/des.rs": "__crypt_des setkey encrypt",
    "crates/velc-crypt/src/blowfish.rs": "__crypt_blowfish",
    "crates/velc-path/src/lib.rs": "basename dirname",
    "crates/velc-setxid/src/standalone.rs": "initgroups",
    "crates/velc-termios/src/standalone.rs": "__ptsname_r cfgetispeed cfgetospeed cfmakeraw grantpt",
    "crates/velc-mb/src/locale_ext.rs": "localeconv",
    "crates/velc-linux/src/path.rs": "getcwd realpath",
    "crates/velc-c/src/string.rs": "strdup strndup",
    "crates/velc-integer/src/lib.rs": "abs labs llabs imaxabs div ldiv lldiv imaxdiv ffs ffsl ffsll swab",
    "crates/velc-ctype/src/lib.rs": "isalnum isalpha isascii isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit tolower toupper toascii __isalnum_l __isalpha_l __isblank_l __iscntrl_l __isdigit_l __isgraph_l __islower_l __isprint_l __ispunct_l __isspace_l __isupper_l __isxdigit_l __tolower_l __toupper_l",
    "crates/velc-wintparse/src/standalone.rs": "wcstol wcstoll wcstoimax wcstoul wcstoull wcstoumax",
    "crates/velc-intparse/src/standalone.rs": "atoi atol atoll strtol strtoll strtoul strtoull strtoimax strtoumax a64l l64a",
}
ATTR = re.compile(r"#\s*\[\s*verifier\s*::\s*(\w+)(?:\((\d+)\))?\s*\]")
RLIMITS = {
    "crates/velc-sort/src/lib.rs": {"sift": 30, "reorder": 30, "bottom_up": 50},
    "crates/velc-net_unit/src/checks.rs": {"ipv4": 20, "ipv6": 20},
    "crates/velc-strtod/src/ring_words.rs": {"align": 20},
}
# Loops that may run forever: the kernel can interrupt every sleep and take
# nothing of what a stream sends, and other threads can always be faster. Their
# safety and their contracts are proved; verification/liveness has models of
# when some of them end.
ENDLESS = {
    # Weak compare-exchange can fail while another draw or reseed changes the word.
    "crates/velc-os/src/rng.rs": "rand",
    # The kernel or another thread ends the operations.
    "crates/velc-aio/src/list.rs": "wait",
    # A signal can interrupt every read.
    "crates/velc-cat/src/standalone.rs": "read_into",
    "crates/velc-dirfd/src/scan.rs": "collect",
    "crates/velc-ftw/src/standalone.rs": "next iterate",
    "crates/velc-glob/src/tree.rs": "search walk",
    "crates/velc-ldso/src/mapping.rs": "contents",
    "crates/velc-lock/src/sleeping.rs": "queue",
    "crates/velc-lock/src/vm.rs": "wait_for",
    # A file, a server or the clock decides.
    "crates/velc-netdb/src/service.rs": "by_name by_port",
    "crates/velc-resolver/src/conf.rs": "skip_line load",
    "crates/velc-resolver/src/hostent.rs": "reverse_hosts",
    "crates/velc-resolver/src/name.rs": "from_hosts",
    "crates/velc-resolver/src/transport.rs": "receive_all run",
    "crates/velc-scan/src/item.rs": "solid",
    "crates/velc-scan/src/lib.rs": "integer",
    "crates/velc-scan/src/real.rs": "exponent lex long zeros",
    "crates/velc-scan/src/text.rs": "field",
    "crates/velc-sem/src/standalone.rs": "try_take post wait_for_token",
    "crates/velc-stdio/src/stream_lock.rs": "contend",
    "crates/velc-stdio/src/buffer.rs": "send",
    "crates/velc-stdio/src/wide_scan.rs": "solid text",
    # The decoder of another unit ends every character.
    "crates/velc-stdio/src/wide_streams.rs": "next_oriented",
    "crates/velc-thread/src/rwlock.rs": "enter leave",
    "crates/velc-temp/src/entropy.rs": "gather",
    "crates/velc-thread_sync_extra/src/standalone.rs": "begin_once enter spin_wait meet await_turn depart destroy_count",
    "crates/velc-wait/src/normal.rs": "wait_for",
    "crates/velc-wait/src/standalone.rs": "enter",
    # A trial, no part of the library: a lock and a gate that wait for another thread.
    "verification/weak/view/lib.rs": "add begin",
}
# Specifications the solver sees only where a proof reveals them. This trusts nothing.
OPAQUE_SPECS = {"crates/velc-sort/src/lib.rs": ("permutation_rel", "tied"),
                "crates/velc-net_unit/src/wire_comp.rs": ("chain",),
                "crates/velc-random/src/standalone.rs": ("lcg64_spec",),
                "crates/velc-strtod/src/ring_words.rs": ("upward_carry", "divided_words"),
                "crates/velc-wctype/src/standalone.rs": ("encodes", "decoded", "packed_rows"),
                "crates/velc-stdio/src/wide_streams.rs": ("widened",)}
# Types whose content only trusted bodies know: ghost ones, and a C function.
OPAQUE_TYPES = {"crates/velc-aio/src/standalone.rs": "pub struct Aiocb",
                "crates/velc-aio/src/list.rs": ("pub(super) tracked struct Operation", "pub(super) tracked struct Notice"),
                "crates/velc-thread/src/keys.rs": ("struct Place", "struct End"),
                "crates/velc-base/src/errno.rs": "tracked struct Mine",
                "crates/velc-sem/src/shared.rs": "pub tracked struct Call",
                "crates/velc-search/src/table.rs": "pub tracked struct Lent",
                "crates/velc-stdio/src/narrow_wide.rs": "pub(super) tracked struct Here",
                "crates/velc-sort/src/lib.rs": "tracked struct Answers",
                "crates/velc-alloc/src/allocator.rs": "struct Drawer",
                "crates/velc-alloc/src/memory.rs": "pub(super) tracked struct Extent",
                "crates/velc-alloc/src/pool.rs": "struct Berth",
                "crates/velc-alloc/src/guarded.rs": "struct Cell",
                "crates/velc-base/src/alone.rs": ("pub struct Alone", "pub struct Settled"),
                "crates/velc-lock/src/locked.rs": "struct Inside",
                "crates/velc-lock/src/word.rs": "pub tracked struct Permission",
                "crates/velc-lock/src/seen.rs": ("pub tracked struct Eyes", "pub tracked struct Hand"),
                "crates/velc-wait/src/gate.rs": "pub(super) tracked struct Promise",
                "crates/velc-wait/src/queue.rs": "pub struct Root",
                "crates/velc-ffi/src/key_read.rs": "pub(crate) tracked struct Memory",
                "crates/velc-ldso/src/mapping.rs": "pub tracked struct Space",
                "crates/velc-ldso/src/audit.rs": "pub tracked struct Memory",
                "crates/velc-ldso/src/shelf.rs": "pub tracked struct Block",
                "crates/velc-lock/src/futex.rs": "pub tracked struct Queue",
                "crates/velc-thread_sync_extra/src/standalone.rs": "pub struct Init",
                "crates/velc-stdio/src/buffer.rs": "pub struct Reader",
                "crates/velc-stdio/src/sink.rs": "pub(super) tracked struct Grant",
                "crates/velc-stdio/src/arguments.rs": "pub(super) struct Args",
                "crates/velc-stdio/src/wide_print.rs": "tracked struct Letters",
                "crates/velc-stdio/src/reads.rs": ("tracked struct Block", "pub(super) struct Stream"),
                "crates/velc-stdio/src/wide_scan.rs": ("struct Input", "tracked struct Block"),
                "crates/velc-cat/src/gettext.rs": "struct Block",
                "crates/velc-cat/src/standalone.rs": "tracked struct Mapping",
                "crates/velc-base/src/auxv.rs": ("pub tracked struct Slots", "pub tracked struct Pairs"),
                "crates/velc-base/src/environment.rs": ("pub tracked struct Text", "pub tracked struct Vector"),
                "crates/velc-dirfd/src/io.rs": "pub(crate) struct Errno",
                "crates/velc-dirfd/src/names.rs": "pub struct Copied",
                "crates/velc-dirfd/src/scan.rs": "struct Choice",
                "crates/velc-glob/src/system.rs": ("pub struct Dir", "pub struct Pattern", "pub struct Errno", "pub struct Handler"),
                "crates/velc-scan/src/lib.rs": ("struct Args", "struct Stream"),
                "crates/velc-scan/src/text.rs": ("tracked struct Block", "tracked struct Array"),
                "crates/velc-strftime/src/standalone.rs": "struct Key",
                "crates/velc-ftw/src/system.rs": ("pub struct Dir", "pub struct Here", "pub struct Callback"),
                "crates/velc-avl/src/order.rs": ("pub struct Order", "pub struct Calls", "pub struct Heir"),
                "crates/velc-spawn/src/child.rs": "pub struct Program",
                "crates/velc-spawn/src/actions.rs": "pub struct Actions",
                "crates/velc-search/src/array.rs": "pub struct Test"}
# Constant C strings, whose number is all that is claimed.
OPAQUE_TABLES = {"crates/velc-strftime/src/standalone.rs": "DAYS|MONTHS|HALVES|FORMATS"}
# Types of ordinary Rust that a contract names, without a statement about them.
NAMED_TYPES = {
    **{path: ("CVoidSpec", r"#\[allow\(dead_code\)\]\s*pub struct CVoidSpec\(core::ffi::c_void\);")
       for path in ("crates/velc-mem/src/lib.rs", "tests/sort-search/entry.rs")},
    "crates/velc-stdio/src/output_bounds.rs": ("ExFile", r"#\[verifier::external_body\]\s*pub\(super\) struct ExFile\(File\);"),
}
# Loops whose proof sees the facts from before the loop. This takes nothing for
# granted; the contract of an atomic update cannot be named in an invariant.
OPEN_LOOPS = {"crates/velc-sem/src/standalone.rs": "wait_once", "crates/velc-lock/src/futex.rs": "park|wait_in_crowd",
              "crates/velc-lock/src/vm.rs": "rest",
              "crates/velc-thread_sync_extra/src/standalone.rs": "park_phase|park_leaving",
              "crates/velc-wait/src/normal.rs": "park"}
DECL = re.compile(r"(?:(?:pub(?:\([^)]+\))?|const|unsafe|proof|extern\s*\"C\")\s+)*fn\s+(\w+)")
UNREVIEWED = re.compile(
    r"\b(?:admit|assume|assume_specification|axiom|assume_type_specification|assume_specification_for)\s*[(<\[]"
    r"|#\s*\[\s*verifier\s*\("
)


def files():
    selected = {'verification/mutants.py', 'tests/complex80-acos/README.md', 'tests/complex80-acos/limits.c', 'tests/complex80-acos/parity.sh', 'tests/complex80-acos/native-negative.sh', 'tests/complex80-acos/strict.c', 'crates/velc-x87round/LICENSE-CACOS80', 'crates/velc-x87round/CACOS80-SOURCE.sha256', 'crates/velc-x87round/generate-cacos80.py', 'tests/complex80-asin/README.md', 'tests/complex80-asin/limits.c', 'tests/complex80-asin/parity.sh', 'tests/complex80-asin/lip.c', 'tests/complex80-asin/native-negative.sh', 'crates/velc-x87round/generate-casin80.py', 'tests/complex80-asin/strict.c', 'crates/velc-x87round/LICENSE-CASIN80', 'crates/velc-x87round/CASIN80-SOURCE.sha256', 'crates/velc-x87round/gen.py', 'tests/complex80-atan/README.md', 'tests/complex80-atan/limits.c', 'tests/complex80-atan/parity.sh', 'tests/complex80-atan/native-negative.sh', 'tests/complex80-atan/strict.c', 'crates/velc-x87round/LICENSE-CATAN80', 'crates/velc-x87round/CATAN80-SOURCE.sha256', 'crates/velc-x87round/gen.py', 'crates/velc-besseln/BESSELNF-SOURCE.sha256', 'crates/velc-besseln/LICENSE-BESSELNF', 'crates/velc-besseln/regenerate-float.py', 'tests/math-besselnf/README.md', 'tests/math-besselnf/negative.sh', 'tests/math-besselnf/oracle.py', 'tests/math-besselnf/parity.sh', 'tests/math-besselnf/strict.c', 'crates/velc-besseln/LICENSE-BESSELN', 'crates/velc-besseln/SOURCE.sha256', 'crates/velc-besseln/regenerate.py', 'tests/math-besseln/README.md', 'tests/math-besseln/negative.sh', 'tests/math-besseln/oracle.py', 'tests/math-besseln/parity.sh', 'tests/math-besseln/strict.c', 'crates/velc-bessel0/BESSEL1F-SOURCE.sha256', 'crates/velc-bessel0/LICENSE-BESSEL1F', 'crates/velc-bessel0/regenerate-float1.py', 'tests/math-bessel1f/README.md', 'tests/math-bessel1f/negative.sh', 'tests/math-bessel1f/oracle.py', 'tests/math-bessel1f/parity.sh', 'tests/math-bessel1f/strict.c', 'crates/velc-bessel0/BESSEL0F-SOURCE.sha256', 'crates/velc-bessel0/LICENSE-BESSEL0F', 'crates/velc-bessel0/regenerate-float0.py', 'tests/math-bessel0f/README.md', 'tests/math-bessel0f/negative.sh', 'tests/math-bessel0f/oracle.py', 'tests/math-bessel0f/parity.sh', 'tests/math-bessel0f/strict.c', 'crates/velc-bessel0/BESSEL1-SOURCE.sha256', 'crates/velc-bessel0/LICENSE-BESSEL1', 'crates/velc-bessel0/regenerate-first.py', 'tests/math-bessel1/README.md', 'tests/math-bessel1/negative.sh', 'tests/math-bessel1/oracle.py', 'tests/math-bessel1/parity.sh', 'tests/math-bessel1/strict.c', 'crates/velc-bessel0/LICENSE-BESSEL0', 'crates/velc-bessel0/SOURCE.sha256', 'crates/velc-bessel0/regenerate.py', 'tests/math-bessel0/README.md', 'tests/math-bessel0/negative.sh', 'tests/math-bessel0/oracle.py', 'tests/math-bessel0/parity.sh', 'tests/math-bessel0/strict.c', 'crates/velc-lgammal/LICENSE-LGAMMAL', 'crates/velc-lgammal/SOURCE.sha256', 'crates/velc-lgammal/regenerate.py', 'tests/math-lgammal/README.md', 'tests/math-lgammal/abi.py', 'tests/math-lgammal/negative.sh', 'tests/math-lgammal/oracle.py', 'tests/math-lgammal/parity.sh', 'tests/math-lgammal/strict.c', 'crates/velc-lgammar/PLAIN-SOURCE.sha256', 'tests/math-plainlgamma/README.md', 'tests/math-plainlgamma/abi.py', 'tests/math-plainlgamma/only.c', 'tests/math-plainlgamma/parity.sh', 'tests/math-plainlgamma/state.c', 'crates/velc-lgammar/LICENSE-LGAMMAR', 'crates/velc-lgammar/SOURCE.sha256', 'crates/velc-lgammar/regenerate.py', 'tests/math-lgammar/README.md', 'tests/math-lgammar/abi.py', 'tests/math-lgammar/negative.sh', 'tests/math-lgammar/oracle.py', 'tests/math-lgammar/parity.sh', 'tests/math-lgammar/strict.c', 'tests/sdk/required-reference-constants.json', 'tests/sdk/required-constants-negative.py', 'crates/velc-gamma80/LICENSE-GAMMA80', 'crates/velc-gamma80/SOURCE.sha256', 'crates/velc-gamma80/regenerate.py', 'tests/math-gamma80/README.md', 'tests/math-gamma80/negative.sh', 'tests/math-gamma80/oracle.py', 'tests/math-gamma80/parity.sh', 'tests/math-gamma80/strict.c', 'tests/math-gamma/README.md', 'tests/math-gamma/oracle.py', 'tests/math-gamma/parity.sh', 'tests/math-gamma/strict.c', 'crates/velc-gamma/LICENSE-MUSL', 'crates/velc-gamma/REFERENCE.sha256', 'tests/complex80-tan/README.md', 'tests/complex80-tan/limits.c', 'tests/complex80-tan/negative.sh', 'tests/complex80-tan/parity.sh', 'tests/complex80-tan/strict.c', 'crates/velc-cexp/CASIN-REFERENCE.sha256', 'crates/velc-cexp/LICENSE-CASIN-MUSL', 'tests/math-casin/README.md', 'tests/math-casin/limits.c', 'tests/math-casin/negative.sh', 'tests/math-casin/oracle.py', 'tests/math-casin/parity.sh', 'tests/math-casin/strict.c', 'tests/math-cpowl/limits.c', 'tests/math-cpowl/regenerate.py', 'tests/math-cpowl/strict.c', 'tests/math-cpowl/oracle.py', 'tests/math-cpowl/negative.sh', 'tests/math-cpowl/recover-source.c', 'tests/math-cpowl/parity.sh', 'tests/math-cpowl/README.md', 'crates/velc-x87round/LICENSE-CPOWL-MUSL', 'crates/velc-x87round/CPOWL-REFERENCE.sha256', 'crates/velc-exp10/EXP10L-REFERENCE.sha256', 'crates/velc-exp10/LICENSE-EXP10L-MUSL', 'crates/velc-exp10/regenerate-exp10l.py', 'tests/math-exp10l/README.md', 'tests/math-exp10l/negative.sh', 'tests/math-exp10l/oracle.py', 'tests/math-exp10l/parity.sh', 'tests/math-exp10l/strict.c', 'crates/velc-pow80/LICENSE-POW80', 'crates/velc-pow80/SOURCE.sha256', 'crates/velc-pow80/regenerate.py', 'tests/math-pow80/README.md', 'tests/math-pow80/negative.sh', 'tests/math-pow80/oracle.py', 'tests/math-pow80/parity.sh', 'tests/math-pow80/strict.c', 'crates/velc-cexp/CATAN-REFERENCE.sha256', 'crates/velc-cexp/LICENSE-CATAN', 'tests/math-catan/README.md', 'tests/math-catan/limits.c', 'tests/math-catan/oracle.py', 'tests/math-catan/parity.sh', 'tests/math-catan/strict.c', 'crates/velc-cexp/CTANH-REFERENCE.sha256', 'crates/velc-cexp/LICENSE-CTANH-BSD', 'tests/math-ctanh/README.md', 'tests/math-ctanh/negative.sh', 'tests/math-ctanh/oracle.py', 'tests/math-ctanh/parity.sh', 'tests/math-ctanh/strict.c', 'crates/velc-math/LICENSE-FMA80', 'crates/velc-math/UPSTREAM-FMA80-SHA256', 'crates/velc-math/regenerate-fma80.py', 'tests/math-fma80/README.md', 'tests/math-fma80/negative.sh', 'tests/math-fma80/oracle.py', 'tests/math-fma80/parity.sh', 'tests/math-fma80/strict.c', 'tests/complex80-trig/limits.c', 'tests/complex80-trig/strict.c', 'tests/complex80-trig/parity.sh', 'tests/complex80-trig/README.md', 'crates/velc-x87round/LICENSE-COMPLEX80-TRIG-MUSL', 'crates/velc-x87round/COMPLEX80-TRIG-REFERENCE.sha256', 'crates/velc-erf/ERF80-REFERENCE.sha256', 'crates/velc-erf/LICENSE-ERF80', 'tests/math-erf80/README.md', 'tests/math-erf80/oracle.py', 'tests/math-erf80/parity.sh', 'tests/math-erf80/strict.c', 'crates/velc-cexp/CCOSH-REFERENCE.sha256', 'crates/velc-cexp/LICENSE-CCOSH-BSD', 'tests/math-ccosh/README.md', 'tests/math-ccosh/oracle.py', 'tests/math-ccosh/parity.sh', 'tests/math-ccosh/strict.c', 'tests/math-trig80/capture.S', 'tests/math-trig80/immediate-status.sh', 'tests/math-tan80/README.md', 'tests/math-tan80/negative.sh', 'tests/math-tan80/oracle.py', 'tests/math-tan80/parity.sh', 'tests/math-tan80/strict.c', 'crates/velc-math/trig80/TAN80-REFERENCE.sha256', 'crates/velc-math/trig80/LICENSE-SUN-TAN80', 'crates/velc-math/trig80/LICENSE-MUSL', 'crates/velc-math/trig80/LICENSE-SUN', 'crates/velc-math/trig80/UPSTREAM-SHA256', 'tests/math-trig80/README.md', 'tests/math-trig80/certificate.py', 'tests/math-trig80/negative.sh', 'tests/math-trig80/oracle.py', 'tests/math-trig80/parity.sh', 'tests/math-trig80/strict.c', 'tests/math-invtrig80/README.md', 'tests/math-invtrig80/endpoint.c', 'tests/math-invtrig80/negative.sh', 'tests/math-invtrig80/oracle.py', 'tests/math-invtrig80/parity.sh', 'tests/math-invtrig80/strict.c', "tests/strtod/COMPACT_DENOMINATOR.md","tests/strtod/compact-denominator-negative.sh",'crates/velc-cexp/CSINH-REFERENCE.sha256', 'crates/velc-cexp/LICENSE-CSINH-BSD', 'tests/math-csinh/README.md', 'tests/math-csinh/oracle.py', 'tests/math-csinh/parity.sh', 'tests/math-csinh/rescue.c', 'tests/math-csinh/strict.c', "tests/strtod/RATIO_STAGE.md","tests/strtod/ratio-stage-negative.sh","tests/strtod/width-matrix.c","tests/strtod/width-check.sh",'crates/velc-cpow/LICENSE-MUSL', 'crates/velc-cpow/REFERENCE.sha256', 'tests/math-cpow/README.md', 'tests/math-cpow/negative.sh', 'tests/math-cpow/oracle.py', 'tests/math-cpow/parity.sh', 'tests/math-cpow/rescue.c', 'tests/math-cpow/strict.c', 'crates/velc-x87round/CLOGL-REFERENCE.sha256', 'crates/velc-x87round/LICENSE-CLOGL-MUSL', 'tests/math-clogl/README.md', 'tests/math-clogl/limits.c', 'tests/math-clogl/oracle.py', 'tests/math-clogl/parity.sh', 'tests/math-clogl/strict.c', 'crates/velc-math/LICENSE-HYPER80-MUSL', 'crates/velc-math/UPSTREAM-HYPER80-SHA256', 'tests/math-hyper80/README.md', 'tests/math-hyper80/negative.sh', 'tests/math-hyper80/oracle.py', 'tests/math-hyper80/parity.sh', 'tests/math-hyper80/strict.c', 'crates/velc-invhyper80/LICENSE-MUSL', 'crates/velc-invhyper80/REFERENCE.sha256', 'tests/math-invhyper80/README.md', 'tests/math-invhyper80/negative.sh', 'tests/math-invhyper80/oracle.py', 'tests/math-invhyper80/parity.sh', 'tests/math-invhyper80/strict.c', 'crates/velc-x87round/COMPLEX80-COMPAT-REFERENCE.sha256', 'crates/velc-x87round/LICENSE-COMPLEX80-COMPAT-MUSL', 'tests/complex80-compat/README.md', 'tests/complex80-compat/limits.c', 'tests/complex80-compat/parity.sh', 'tests/complex80-compat/strict.c', 'crates/velc-math/LICENSE-SIGNIFICAND-MUSL', 'crates/velc-math/UPSTREAM-SIGNIFICAND-SHA256', 'tests/math-significand/README.md', 'tests/math-significand/negative.sh', 'tests/math-significand/oracle.py', 'tests/math-significand/parity.sh', 'tests/math-significand/strict.c', 'tests/floorceil-denormal/README.md', 'tests/floorceil-denormal/floorceil-oracle.py', 'tests/floorceil-denormal/floorceil.c', 'tests/floorceil-denormal/parity.sh', 'tests/nearby-daz/README.md', 'tests/nearby-daz/nearby-broad.c', 'tests/nearby-daz/oracle.py', 'tests/nearby-daz/parity.sh', 'tests/rint-daz/README.md', 'tests/rint-daz/negative.sh', 'tests/rint-daz/parity.sh', 'tests/rint-daz/rint-broad.c', 'tests/rint-daz/rint-direct-all.c', 'tests/rint-daz/rint-oracle.py', 'crates/velc-math/LICENSE-SCALB-SUN', 'crates/velc-math/UPSTREAM-SCALB-SHA256', 'tests/math-scalb/README.md', 'tests/math-scalb/negative.sh', 'tests/math-scalb/oracle.py', 'tests/math-scalb/parity.sh', 'tests/math-scalb/strict.c', 'crates/velc-exp10/LICENSE-MUSL', 'crates/velc-exp10/REFERENCE.sha256', 'tests/math-exp10/README.md', 'tests/math-exp10/negative.sh', 'tests/math-exp10/oracle.py', 'tests/math-exp10/parity.sh', 'tests/math-exp10/strict.c', 'crates/velc-x87round/ATAN80-REFERENCE.sha256', 'crates/velc-x87round/LICENSE-ATAN80-MUSL', 'tests/math-atan80/README.md', 'tests/math-atan80/oracle.py', 'tests/math-atan80/parity.sh', 'tests/math-atan80/strict.c', 'crates/velc-cexp/LICENSE-BSD-2', 'crates/velc-cexp/REFERENCE.sha256', 'tests/math-cexp/README.md', 'tests/math-cexp/negative.sh', 'tests/math-cexp/oracle.py', 'tests/math-cexp/parity.sh', 'tests/math-cexp/strict.c', 'crates/velc-math/LICENSE-SELECT80-MUSL', 'crates/velc-math/UPSTREAM-SELECT80-SHA256', 'tests/math-select80/negative.sh', 'tests/math-select80/oracle.py', 'tests/math-select80/parity.sh', 'tests/math-select80/strict.c', 'crates/velc-math/LICENSE-CBRT80-SUN', 'crates/velc-math/UPSTREAM-CBRT80-SHA256', 'tests/math-cbrt80/README.md', 'tests/math-cbrt80/negative.sh', 'tests/math-cbrt80/oracle.py', 'tests/math-cbrt80/parity.sh', 'tests/math-cbrt80/strict.c', 'crates/velc-math/LICENSE-REM80-MUSL', 'crates/velc-math/UPSTREAM-REM80-SHA256', 'tests/math-rem80/README.md', 'tests/math-rem80/negative.sh', 'tests/math-rem80/oracle.py', 'tests/math-rem80/parity.sh', 'tests/math-rem80/strict.c', 'tests/account-output/fixture.c', 'tests/account-output/check.sh', "tests/math-logb80/parity.sh", "tests/math-logb80/negative.sh", "tests/math-logb80/strict.c", "tests/math-logb80/oracle.py", "crates/velc-math/LICENSE-LOGB80-MUSL", "crates/velc-math/UPSTREAM-LOGB80-SHA256", "tests/math-fmaf/parity.sh", "tests/math-fmaf/negative.sh", "tests/math-fmaf/strict.c", "tests/math-fmaf/oracle.py", "crates/velc-math/LICENSE-FMAF-BSD-2", "crates/velc-math/UPSTREAM-FMAF-SHA256", 'tests/scan-alloc/fixture.c', 'tests/scan-alloc/fault.c', 'tests/scan-alloc/check.sh', 'tests/watch-applet/README.md', 'tests/watch-applet/check.py', 'tests/watch-applet/worker.c', 'tests/watch-applet/transport.c', 'benches/medium-map/README.md', 'benches/medium-map/replay-rounds.jsonl', 'benches/medium-map/replay-summary.txt', 'benches/medium-map/allocator-aa.py', 'benches/medium-map/medium-benchmark.c', 'tests/timeout-applet/README.md','tests/timeout-applet/check.py','tests/timeout-applet/worker.c','tests/timeout-applet/transport.c','tests/timeout-applet/launcher.c','benches/sqlite/s25-allocation.jsonl', 'tests/allocator-map-reuse/fixture.c', 'tests/allocator-map-reuse/check.sh', 'tests/allocator-map-reuse/README.md', 'tests/allocator-map-reuse/negative.sh', 'tests/alloc-surge/check.sh', 'benches/sqlite/rerun-s25.py', 'benches/sqlite/rss-child.c', 'benches/sqlite/allocdiag.c', 'benches/sqlite/S25-README.md', 'benches/sqlite/s25-evidence.jsonl', 'tests/alloc-surge/negative.sh', 'tests/alloc-surge/fixture.c', 'tests/stdio-compat/fixture.c', 'tests/stdio-compat/check.sh', 'verification/real-math/decomp-values.md', 'tests/freopen/README.md', 'tests/freopen/check.sh', 'tests/freopen/fault.c', 'tests/freopen/fixture.c', 'crates/velc-math/LICENSE-CSQRT-BSD-2', 'crates/velc-math/REFERENCE-CSQRT.sha256', 'tests/math-csqrt/README.md', 'tests/math-csqrt/oracle.py', 'tests/math-csqrt/parity.sh', 'tests/math-csqrt/strict.c', 'verification/real-math/csqrt-real.py', 'tests/wmemstream/README.md', 'tests/wmemstream/check.sh', 'tests/wmemstream/fault.c',
                'tests/wmemstream/fixture.c', 'tests/wmemstream/buffered.c', 'tests/wmemstream/buffer-fault.c', 'tests/bulk-write/README.md', 'tests/bulk-write/bench.c', 'tests/bulk-write/check.sh', 'tests/bulk-write/fault.c', 'tests/bulk-write/measure.py', 'tests/bulk-write/pipe.c', 'tests/fgetln/README.md', 'tests/fgetln/check.sh', 'tests/fgetln/fault.c', 'tests/fgetln/fixture.c', 'crates/velc-math/EXP2-REFERENCE.sha256', 'crates/velc-math/EXP2F-REFERENCE.sha256', 'tests/math-exp2/README.md', 'tests/math-exp2/bench.c', 'tests/math-exp2/bench.py', 'tests/math-exp2/oracle.py', 'tests/math-exp2/parity.sh', 'tests/math-exp2/performance.sh', 'tests/math-exp2/strict.c', 'verification/real-math/exp2-real.py', 'tests/err/README.md', 'tests/err/check.sh', 'tests/err/dependency.c', 'tests/err/dependency_main.c', 'tests/err/fixture.c', "tests/alloc-align/pair.c", "tests/alloc-align/check.sh", 'tests/math-sincos/README.md', 'tests/math-sincos/bench.c', 'tests/math-sincos/bench.py', 'tests/math-sincos/oracle.py', 'tests/math-sincos/parity.sh', 'tests/math-sincos/performance.sh', 'tests/math-sincos/strict.c', "tests/alloc-contention/negative.sh", "tests/alloc-contention/benchmark.c", "tests/alloc-contention/bench.sh", "tests/alloc-contention/bench.py", 'crates/velc-hypot80/LICENSE-MUSL', 'crates/velc-hypot80/NUMERICAL-BOUNDARY.md', 'crates/velc-hypot80/REFERENCE.sha256', 'tests/math-hypot80/oracle.py', 'tests/math-hypot80/parity.sh', 'tests/math-hypot80/strict.c', "tests/alloc-fork/fixture.c", "tests/alloc-fork/interleave.c", "tests/alloc-fork/check.sh", 'tests/runtime-forest/graph.py', "tools/get-gnu-make.sh","tests/math-exp80/parity.sh", "tests/math-exp80/strict.c", "tests/math-exp80/oracle.py", "crates/velc-math/LICENSE-EXP80-MUSL", "crates/velc-math/UPSTREAM-EXP80-SHA256", "crates/velc-math/EXP80-NUMERICAL-BOUNDARY.md", "tests/math-log80/parity.sh", "tests/math-log80/strict.c", "tests/math-log80/oracle.py", "crates/velc-math/LICENSE-LOG80-MUSL", "crates/velc-math/UPSTREAM-LOG80-SHA256", "crates/velc-math/LOG80-NUMERICAL-BOUNDARY.md", 'tests/cookie/check.sh', 'tests/cookie/fault.c', 'tests/cookie/fixture.c', 'crates/velc-erf/LICENSE-SUN', 'crates/velc-erf/REFERENCE.sha256', 'tests/math-erf/oracle.py', 'tests/math-erf/parity.sh', 'tests/math-erf/strict.c', 'tests/exec-list/README.md', 'tests/exec-list/check.sh', 'tests/exec-list/fixture.c', 'tests/exec-list/generate.py', "tests/math-round80/parity.sh", "tests/math-round80/strict.c", "tests/math-round80/oracle.py", "crates/velc-round80/LICENSE-MUSL", "crates/velc-round80/REFERENCE.sha256", "tests/math-complex/parity.sh", "tests/math-complex/strict.c", "tests/math-complex/oracle.py", "crates/velc-math/LICENSE-COMPLEX-MUSL", "crates/velc-math/REFERENCE-COMPLEX.sha256", 'crates/velc-math/LICENSE-DECOMP80-MUSL', 'crates/velc-math/UPSTREAM-DECOMP80-SHA256', 'tests/math-decomp80/oracle.py', 'tests/math-decomp80/parity.sh', 'tests/math-decomp80/strict.c', 'tests/start-dag/check.sh', 'tests/start-dag/graph.py', 'tests/start-dag/scope.c', "tests/stdio-ext/check.sh", "tests/stdio-ext/fixture.c", 'crates/velc-x87round/LICENSE-MUSL', 'crates/velc-x87round/REFERENCE.sha256', 'tests/math-x87round/oracle.py', 'tests/math-x87round/parity.sh', 'tests/math-x87round/strict.c', 'tests/start-forest/app.c', 'tests/start-forest/application.c', 'tests/start-forest/application.sh', 'tests/start-forest/check.py', 'tests/start-forest/check.sh', 'tests/start-forest/limits.py', 'tests/start-forest/node.c', 'tests/start-forest/small-stack.c', 'tests/start-forest/stack.sh', "verification/real-math/powf-real.py", "verification/real-math/tanf-real.py",'tests/stream-fast/check.sh', 'tests/stream-fast/fixture.c', 'tests/stream-fast/syscalls.c', "tests/start-chain-tls/check.sh","tests/start-chain-tls/node.c","tests/start-chain-tls/app.c","tests/math-tanf/parity.sh", "tests/math-tanf/strict.c", "tests/math-tanf/oracle.py", "crates/velc-math/trig32/TANF-PROVENANCE", "crates/velc-math/trig32/TANF-SHA256", "crates/velc-math/ATAN32-PROVENANCE", "crates/velc-math/ATAN32-SHA256", "crates/velc-math/INVERSE32-PROVENANCE", "crates/velc-math/INVERSE32-SHA256", "tests/math-atan32/parity.sh", "tests/math-atan32/strict.c", "tests/math-atan32/oracle.py", "tests/math-inverse32/parity.sh", "tests/math-inverse32/strict.c", "tests/math-inverse32/oracle.py", 'tests/start-chain/app.c', 'tests/start-chain/check.sh', 'tests/start-chain/node.c', 'tests/zlib/relay-main.c', 'tests/zlib/relay.c', 'tests/bzip2/check.sh', 'tests/bzip2/sources.sha256', 'tools/get-bzip2.sh', "tests/math-powf/parity.sh", "tests/math-powf/strict.c", "tests/math-powf/oracle.py", "crates/velc-math/POWF-PROVENANCE", "crates/velc-math/UPSTREAM-POWF-SHA256", 'crates/velc-math/LICENSE-SELECTION-MUSL', 'crates/velc-math/UPSTREAM-SELECTION-SHA256', 'tests/math-selection/oracle.py', 'tests/math-selection/parity.sh', 'tests/math-selection/strict.c', 'tests/default-stdio/check.sh', 'tests/default-stdio/fixture.c', 'tests/exit-registry/README.md', 'tests/exit-registry/check.sh', 'tests/exit-registry/fixture.c', 'crates/velc-math/LICENSE-REMQUO-MUSL', 'crates/velc-math/UPSTREAM-REMQUO-SHA256', 'tests/math-remquo/oracle.py', 'tests/math-remquo/parity.sh', 'tests/math-remquo/strict.c', "tests/sqlite-cli/check.sh", "tests/sqlite-cli/stdin.sql", "tests/sqlite-cli/reopen.sql", "tests/sqlite-cli/restore.sql", "tests/sqlite-cli/restore-backup.sql", "tests/sqlite-cli/error.sql", "tests/math-hyper/parity.sh", "tests/math-hyper/strict.c", "tests/math-hyper/oracle.py", "tests/math-invhyper/parity.sh", "tests/math-invhyper/strict.c", "tests/math-invhyper/oracle.py", "crates/velc-math/LICENSE-HYPER-MUSL", "crates/velc-math/UPSTREAM-HYPER-SHA256", "crates/velc-math/LICENSE-INVHYPER-MUSL", "crates/velc-math/UPSTREAM-INVHYPER-SHA256", 'tests/mremap/check.sh', 'tests/mremap/fixture.c', 'tests/sqlite/check.sh', 'tests/sqlite/fixture.c', 'tools/get-sqlite.sh', "tests/math-near/parity.sh", "tests/math-near/oracle.py", "tests/math-near/strict.c", "crates/velc-math/LICENSE-NEAR-SUN", "crates/velc-math/UPSTREAM-NEAR-SHA256", "tests/math-cbrt/parity.sh", "tests/math-cbrt/oracle.py", "tests/math-cbrt/smoke.c", "crates/velc-math/LICENSE-CBRT", "crates/velc-math/UPSTREAM-CBRT-SHA256", "tests/start-needed/tls.sh","tests/start-needed/tls-main.c","tests/start-needed/tls-leaf.c","tests/start-needed/check.sh","tests/start-needed/main.c","tests/start-needed/leaf.c","tests/confquery/check.sh","tests/confquery/sdk.c","tests/confquery/smoke.c","tests/postimer/check.sh","tests/postimer/sdk.c","tests/postimer/smoke.c","tests/wide-scan-lazy/check.sh", "tests/wide-scan-lazy/fixture.c", "tests/lua-cli/run.py","tests/lua-cli/check.sh","tests/lua-cli/module.c","tests/lua-cli/upstream.sha256","tests/math-lua-trig/parity.sh", "tests/math-lua-trig/tan.c", "tests/math-lua-trig/inverse.c", "tests/math-lua-trig/oracle.py", "tests/math-lua-trig/observe.c", "crates/velc-math/trig/LICENSE-TAN-SUN", "crates/velc-math/LICENSE-INVERSE-SUN", "crates/velc-math/UPSTREAM-INVERSE-TAN-SHA256", "tests/math-logbase/parity.sh", "tests/math-logbase/oracle.py", "tests/math-logbase/oracle.c", "crates/velc-math/LICENSE-LOGBASE-ARM", "crates/velc-math/LICENSE-LOGBASE-SUN", "crates/velc-math/UPSTREAM-LOGBASE-SHA256", "crates/velc-math/generate.py", "tests/wide-scan/check.sh", "tests/wide-scan/fenv.c", "tests/wide-scan/fixture.c", "tests/wide-scan/upstream.sh", "tests/cpuclock/check.sh","tests/cpuclock/smoke.c","tests/cpuclock/sdk.c","tests/pthread-paired/check.sh","tests/pthread-paired/sources.sha256","tests/pdefault/smoke.c","tests/pshared-barrier/smoke.c","tests/alloc/burst.sh", "tests/alloc/burst.c", "benches/alloc/lua/compare.py", "benches/alloc/lua/gc.lua", "benches/alloc/lua/arith.lua", "benches/alloc/lua/strings.lua", "tests/wide-positional/check.sh", "tests/wide-positional/fixture.c", "tests/wide80/check.sh", "tests/wide80/fixture.c", "tests/math-hypot/parity.sh", "tests/math-hypot/oracle.py", "tests/math-hypot/oracle.c", "crates/velc-math/LICENSE-HYPOT-MIT", "crates/velc-math/UPSTREAM-HYPOT-SHA256", "tests/fwprintf/check.sh", "tests/fwprintf/fixture.c", "tests/math-adjacent80/parity.sh", "tests/math-adjacent80/oracle.py", "tests/math-adjacent80/oracle.c", "tests/wide-file/check.sh", "tests/wide-file/fixture.c", "tests/wide-file/upstream.sh", "tests/math-toward/parity.sh", "tests/math-toward/oracle.py", "tests/math-toward/oracle.c", "tests/scandir/check.sh","tests/swprintf/check.sh", "tests/swprintf/fixture.c", "tests/swprintf/upstream.sh", "tests/tls-main-ie/check.sh","tests/tls-main-ie/main-ie.c","tests/tls-main-ie/plugin-ie.c","tests/math-int/parity.sh", "tests/file-scan-float/check.sh", "tests/file-scan-float/fixture.c", "tests/file-scan-float/upstream.sh", "tests/sysvipc/check.sh", "tests/sysvipc/supervise.py", "tests/file-scan/check.sh", "tests/file-scan/fixture.c", "tests/file-scan/width-matrix.c", "tests/file-scan/upstream.sh", "tests/apps/cxx-bounded.cc", "tests/apps/cxx-bounded.sh", "tests/pow/strict.c", "tests/pow/strict.sh", "crates/velc-avl/LICENSE-MIT", "crates/velc-avl/UPSTREAM-SHA256", "tests/memstream/check.sh", "tests/memstream/fixture.c", "tests/memstream/upstream.sh", "verification/trig_certificate.py", "verification/trig32_certificate.py", "crates/velc-math/trig/REDUCER-CERTIFICATE.md", "crates/velc-math/trig/UPSTREAM-SHA256", "tests/netdb/local-check.sh", "tests/netdb/local-test.c", "tests/termios/smoke.c", "crates/velc-netdb/src/LICENSE", "crates/velc-netdb/src/REFERENCES.sha256", "tests/netdb/owned.sh", "tests/apps/busybox_wide_pie.py","tests/math-upstream/screen.py","tests/math-upstream/validate.py","tests/math-upstream/reference.json", "crates/velc-bytes/LICENSE", "crates/velc-bytes/REFERENCES.sha256", "tests/scale/owned.sh", "tests/scale/oracle.sh", "tests/scale/oracle.sha256", "tests/log/smoke.c", "tests/log/oracle.c","tests/log/oracle.py", "crates/velc-math/gen_table.py", "crates/velc-math/LICENSE-LOG-MIT", "tests/pow/smoke.c", "tests/pow/mpfr_check.py", "crates/velc-math/generate-pow.py", "crates/velc-math/trig/LICENSE-SUN", "tests/trig/smoke.c", "crates/velc-math/REFERENCES-ATAN.sha256", "tests/atan/owned.sh", "tests/wctype/smoke.c", "tests/exp/smoke.c", "crates/velc-wctype/source/oracle.c", "crates/velc-wctype/source/generate.py", "crates/velc-math/LICENSE-EXP-MIT", "tests/wmem/smoke.c", "tests/float_sticky/smoke.c", "tests/tmpfile/smoke.c", "tests/tmpfile/fault.c", "tests/wide/smoke.c", "tests/fenv/smoke.c", "tests/process/smoke.c", "tests/fpos/smoke.c",
                "tests/float/smoke.c", "tests/mb/smoke.c", "tests/sigwait/smoke.c",
                "tests/loader/copy.c", "tests/apps/busybox-dynamic.sh", "tests/apps/busybox_dynamic_ownership.py",
                "tests/msg/smoke.c", "tests/decomp/smoke.c", "tests/readbuf/smoke.c",
                "tests/scan/smoke.c", "tests/tzif/smoke.c", "tests/tzif/check.sh",
                "abi/tools/layout_probe.c", "tests/loader/check.sh", "tests/loader/run.py", "tests/loader/smoke.c", "tests/loader/info.c",
                "tools/audit.sh", "abi/musl/hosted.txt", "tests/temp/smoke.c", "tests/timezone/smoke.c", "tests/fnmatch/smoke.c", "tests/round/smoke.c", "tests/lines/smoke.c", "tests/jump/registers.S", "tests/jump/smoke.c", "tests/math/smoke.c",
                "tests/civil/smoke.c", "tests/vector/smoke.c", "tests/fsmeta/smoke.c",
                "tests/seek/smoke.c", "tests/pie/check.sh", "tests/pie/controls.py", "tests/pie/smoke.c",
                "crates/velc-rt/src/check.sh", "Cargo.toml", "Cargo.lock", "crates/velc-base/Cargo.toml", "crates/velc-math/Cargo.toml",
                "rust-toolchain.toml", "Makefile",
                "tools/checkpoint.py", "verification/negative.sh", "tools/velc-cc", "tests/sdk/abi.py", "tests/sdk/check.sh", "tests/sdk/demo.c", "tests/sdk/atomics.c", "tests/sdk/atomics.sh",
                "tests/sdk/atomic-wide-negative.c", "tests/sdk/atomics.md",
                "tests/leaves.sh", "tests/static.sh", "tests/partial.py", "tests/strings/differential_ext.c", "tests/dirfd/guard_probe.rs",
                "tools/get-busybox.sh", "tools/get-libc-test.sh", "tests/apps/busybox.sh", "tests/apps/busybox_cases.py",
                "tests/apps/busybox_wide.py", "tests/apps/busybox_runtime_wide.py", "tests/apps/busybox-wide-profile.json", "tests/apps/rust_linker.py", "tests/apps/rust-std.sh",
                "tests/apps/workload.rs", "tests/apps/hello.rs", "tests/apps/process.rs",
                "tools/build.sh", "tools/static.sh", "tools/env.sh", "tools/bootstrap.sh",
                "crates/velc-rt/src/verification_check.py", "verification/coverage.json",
                "abi/musl/dynamic.txt", "abi/musl/static.txt", ".github/workflows/ci.yml"}
    for pattern in ('tests/mntent/*.sh', 'tests/mntent/*.c', 'tests/memadvice/*.sh', 'tests/memadvice/*.c', 'tests/inotify/*.sh', 'tests/inotify/*.c', 'tests/width/*.c', 'tests/width/*.py', 'tests/width/*.sh', 'tests/atof/*.c', 'tests/atof/*.py', 'tests/atof/*.sh', 'tests/wire/*.c', 'tests/wire/*.py', 'tests/wire/*.sh', 'tests/wcsftime/*.c', 'tests/wcsftime/*.py', 'tests/wcsftime/*.sh', 'tests/strfmon/*.c', 'tests/strfmon/*.py', 'tests/strfmon/*.sh', 'tests/fnlocale/*.c', 'tests/fnlocale/*.py', 'tests/fnlocale/*.sh', 'tools/hosted-fnmatch.S', 'tests/gettext/*.c', 'tests/gettext/*.py', 'tests/gettext/*.sh', 'tests/localedata/*.c', 'tests/localedata/*.py', 'tests/localedata/*.sh', 'tests/regutf/*.c', 'tests/regutf/*.py', 'tests/regutf/*.sh', 'tests/printf-lc/*.sh', 'tests/widecoll/*.c', 'tests/widecoll/*.sh', 'tests/widecoll/*.py', 'tests/scan-wide-bytes/*.c', 'tests/scan-wide-bytes/*.sh', 'tests/wideops/*.c', 'tests/wideops/*.py', 'tests/wideops/*.sh', 'tests/printf-lc/*.c', 'tests/ftw/*.c', 'tests/ftw/*.sh', 'tests/xattr/*.c', 'tests/lua/*.sh', 'tests/lua/*.c', 'tests/lua/*.lua', 'tools/get-lua.sh', 'tests/uchar/*.c', 'tests/uchar/*.sh', 'tests/perror/*.c', 'tests/perror/*.sh', 'tests/zlib/*.c', 'tests/zlib/*.py', 'tests/zlib/*.sh', 'tools/get-zlib.sh', 'tests/atfork/*.sh', 'tests/atfork/*.c', 'tests/glob/*.py', 'tests/glob/*.c', 'tests/glob/*.sh', 'tests/namedsem/check.sh', 'tests/accounts/synthetic-*', 'tests/chain/*.c', 'tests/chain/*.sh', 'tests/spawn/*.c', 'tests/thread/*.c', 'tests/thread/*.sh', 'tests/upstream/*.py', 'tests/upstream/*.json', 'tests/loader/*.c', 'tests/loader/*.sh', 'tests/loader/*.py', 'tests/*/smoke.c', 'tests/scan80/*.c', 'tests/scan80/*.py', 'tests/scan80/*.sh', 'tests/scan-float/*.c', 'tests/scan-float/*.py', 'tests/scan-float/*.sh', 'tests/wintparse/*.c', 'tests/wintparse/*.py', 'tests/wintparse/*.sh', 'tests/wcstof/*.c', 'tests/wcstof/*.py', 'tests/wcstof/*.sh', 'tests/strtold/*.c', 'tests/strtold/*.py', 'tests/strtold/*.sh', 'tests/strptime/*.c', 'tests/strptime/*.py', 'tests/strptime/*.sh', 'tests/pos-printf/*.c', 'tests/pos-printf/*.sh', 'tests/printf80/*.c', 'tests/printf80/*.sh', 'tests/strtod/*.c', 'tests/strtod/*.py', 'tests/strtod/*.sh', 'tests/tzif/fixtures/*', 'crates/**/*.rs', 'crates/**/*.S', 'crates/**/*.s', 'verification/*.py', 'abi/musl/include/**/*.h', 'tests/ctypeloc/*.c', 'tests/ctypeloc/*.py', 'tests/ctypeloc/*.sh', 'tests/dictionary/*.c', 'tests/dictionary/*.py', 'tests/dictionary/*.sh', 'tests/regspan/*.c', 'tests/regspan/*.py', 'tests/regspan/*.sh'):
        selected.update(p.relative_to(ROOT).as_posix() for p in ROOT.glob(pattern))
    selected.update("crates/velc-math/trig32/UPSTREAM-SHA256 tests/alloc-contention/observations.md tests/alloc-contention/observed.tsv tests/alloc-contention/observed-final.tsv tests/bbdiff/check.py tests/bbdiff/README.md tests/protocol/check.sh tests/protocol/sdk.c tests/protocol/README.md tests/sched-native/check.sh tests/sched-native/sdk.c tests/sched-native/README.md tests/statx/check.sh tests/statx/sdk.c tests/statx/README.md tests/stdio-ext/direction.c tests/stdio-ext/readptr.c tests/stdio-ext/readptr.md abi/musl/COMPAT-SDK-NOTICE crates/velc-net/LICENSE-PROTOCOL crates/velc-alloc/README.md tests/localedata/README.md".split())
    selected.update({"tests/stdio-wide-cache/README.md", "tests/stdio-wide-cache/check.sh",
                     "tests/stdio-wide-cache/fixture.c",
                     "tests/upstream/check.py", "tests/upstream/source-lock-regression-values.json"})
    selected.update({"tests/cancel-wait-entry/README.md", "tests/cancel-wait-entry/binding.c",
                     "tests/cancel-wait-entry/check.sh", "tests/cancel-wait-entry/fixture.c",
                     "tests/cancel-wait-entry/negative.sh", "tests/start-public-tls/SCOPE.md",
                     "tests/start-public-tls/check.sh",
                     "tests/upstream/source-lock-runtime-edge.json",
                     "tests/upstream/source-lock-runtime-edge-diagnostic.json"})
    selected.update({"tests/pleval-static/canonical.py", "tests/pleval-static/check.sh",
                     "tests/pleval-static/fixture.c", "tests/pleval-static/source-lock.json",
                     "tests/pleval-value/probe.rs", "tests/pleval-value/check.sh", "tests/pleval-value/fixture.c",
                     "tests/pleval-grammar/check.sh", "tests/pleval-grammar/cases.py",
                     "tests/pleval-grammar/fixture.c", "tests/pleval-grammar/probe.rs",
                     "tests/pleval-grammar/verify.rs"})
    selected.update({"tests/upstream/source-lock-isolated-abi.json", "tests/start-dag/graph.py",
                     "tests/start-dag/scope.c", "tests/runtime-forest/graph.py"})
    selected.update(p.relative_to(ROOT).as_posix()
                    for d in ("pthread-sched-query", "pthread-affinity-query",
                              "stdio-fgetws-step", "s93r-numeric-pie",
                              "stdio-fputws-chunk", "s93r-reverse-miss", "stdio-named-reopen")
                    for p in (ROOT / "tests" / d).iterdir() if p.is_file())
    selected.update({"tests/netdb/addrinfo-slot-negative.sh", "tests/adjtime-next/query-pie.c",
                     "tests/adjtime-next/query-pie.sh"})
    selected.add("tests/allocator-map-reuse/policy-negative.sh")
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/sched-affinity-set").iterdir() if p.is_file())
    selected.update(p.relative_to(ROOT).as_posix() for folder in ("tests/pthread-sched-set","tests/killpg") for p in (ROOT/folder).iterdir() if p.is_file())
    selected.update({"tests/start-needed/lifecycle-boundary.sh","tests/start-needed/lifecycle-boundary.c","tests/start-needed/runtime-ambiguous.sh","tests/start-needed/check.sh","tests/start-needed/README.md","tests/err/check.sh"})
    selected.add("tests/err/exec-with-argv0.c")
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT / "verification/weak").rglob("*") if p.suffix in (".py", ".rs"))
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT / "verification/asm").rglob("*") if p.suffix in (".py", ".sh"))
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/threadclock-sigqueue").iterdir() if p.is_file())
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/sort-adaptive").iterdir() if p.is_file())
    selected.update("crates/velc-netdb/SERVICE-NOTICE tests/ctypeloc/README.md tests/regutf/README.md tests/service/README.md tests/service/check.sh tests/service/sdk.c tests/service/table.txt tests/signalfd/README.md tests/signalfd/check.sh tests/signalfd/sdk.c".split())
    selected.update("tests/lua-cli/stock.py tests/lua-cli/stock.sha256 tests/pi-mutex/lock-bench.c tests/pi-mutex/run-lock.py tests/pi-mutex/observed.tsv".split())
    selected.update("tests/pi-mutex/README.md tests/pi-mutex/check.sh tests/pi-mutex/thread.c".split())
    selected.update("tests/identity-applets/README.md tests/identity-applets/check.py tests/identity-applets/fixture.c".split())
    selected.update("tests/robust/README.md tests/robust/fixture.c tests/robust/check.sh".split())
    selected.update("tests/shared-wait/README.md tests/shared-wait/check.sh tests/shared-wait/fixture.c tests/shared-wait/negative.sh".split())
    selected.update(p.relative_to(ROOT).as_posix() for d in ("ctermid", "getresid") for p in (ROOT/"tests"/d).iterdir() if p.is_file())
    selected.update("tests/s93r-forward-hostent/README.md tests/s93r-forward-hostent/check.sh tests/s93r-forward-hostent/driver.c tests/s93r-forward-hostent/fixture.c tests/s93r-forward-hostent/sdk.sh".split())
    selected.update(["tests/cookie/exit.c", "tests/cookie/exit-check.sh"])
    selected.update(["tests/wordfree/fixture.c", "tests/wordfree/trace.c", "tests/wordfree/check.sh", "tests/wordfree/negative.sh"])
    selected.update("tests/adjtime-next/README.md tests/adjtime-next/query.c tests/adjtime-next/check.sh tests/adjtime-next/negative.sh tests/s93r-reverse-hostent/README.md tests/s93r-reverse-hostent/check.sh tests/s93r-reverse-hostent/fixture.c tests/s93r-reverse-hostent/negative.sh".split())
    selected.update("tests/s92r-linux/README.md tests/s92r-linux/check.sh tests/s92r-linux/negative.sh tests/s92r-linux/query.c tests/s92r-timex/README.md tests/s92r-timex/check.sh tests/s92r-timex/fixture.c tests/s92r-timex/negative.sh tests/s92r-timex/sdk.cc tests/s92r-cookie/README.md tests/s92r-cookie/boundary.c tests/s92r-cookie/check.sh tests/s92r-unmap/README.md tests/s92r-unmap/check.sh tests/strtod/lexical-origin-ordinal-negative.sh".split())
    selected.update("crates/velc-cryptmd5/NOTICE.md crates/velc-cryptsha256/NOTICE crates/velc-cryptsha512/NOTICE tests/crypt-legacy/README.md tests/crypt-legacy/check.sh tests/crypt-legacy/sha256.c tests/crypt-legacy/sha512.c tests/s92r-cryptmd5/README.md tests/s92r-cryptmd5/cases.c tests/s92r-cryptmd5/replay.sh tests/sdk/s92-elf-only.py tests/sdk/s92-scope-negative.py".split())
    selected.update(["tests/netdb/REVERSE_SERVICES.md", "tests/netdb/reverse-services.c", "tests/netdb/reverse-services.sh"])
    selected.update(["tests/strtod/early-hex80.sh", "tests/strtod/early-hex80.c",
                     "tests/strtod/hex-range-traps.sh", "tests/strtod/hex-range-traps.c"])
    selected.update(["tests/remap-file-pages/check.sh", "tests/remap-file-pages/fixture.c", "tests/remap-file-pages/negative.sh", "tests/remap-file-pages/sdk.c", "tests/netdb/REVERSE_LOCAL.md", "tests/netdb/reverse-local.c", "tests/netdb/reverse-local.sh"])
    selected.update(["tests/capget/query.c", "tests/capget/check.sh", "tests/capget/negative.sh"])
    selected.update({"tests/legacy-civil/README.md", "tests/legacy-civil/check.sh", "tests/legacy-civil/fixture.c", "tests/legacy-civil/negative.sh"})
    selected.update({"tests/gettext-legacy/README.md", "tests/gettext-legacy/check.sh", "tests/gettext-legacy/domain.c", "tests/gettext-legacy/mo.c", "tests/gettext-legacy/negative.sh"})
    selected.add("docs/startup-name-probe.md")
    selected.update(["tests/vmlock-all/check.sh", "tests/vmlock-all/fixture.c", "tests/vmlock-all/negative.sh", "tests/vmlock-all/sdk.sh"])
    selected.update(["tests/cookie/mode-guard.c"])
    selected.update(["tests/mb/compare.py", "tests/mb/compare-negative.py"])
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/procfdname").iterdir() if p.is_file())
    selected.update(["tests/fmodeflags/check.sh", "tests/fmodeflags/fixture.c"])
    selected.update(["tests/musl-crt/rcrt-gap.sh", "tests/strtod/compare-negative.sh", "tests/strtod/COMPARE.md"])
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/stdio-alias-policy").iterdir() if p.is_file())
    selected.update(["tests/floorceil-denormal/raw-negative.sh", "tests/floorceil-denormal/raw-daz.c", "tests/floorceil-denormal/predicate-negative.sh","tests/strtod/shift-negative.sh","tests/strtod/SHIFT.md"])
    selected.update(["tests/musl-crt/weak-hooks.sh","tests/musl-crt/weak-hooks.c","tests/musl-crt/section-hooks.S"])
    # What decides which proof, object or member counts.
    selected.update("tools/crates.py tools/with-crates/velc-with tools/with-crates/verus tools/split_unit.py tools/archive_check.py tools/x86_objects.py tools/structure/map.py tools/structure/moved.py tools/ledger/ledger.py tools/aarch64/build.py tools/aarch64/verify.py tools/aarch64/sdk.py tools/aarch64/check.sh tests/crates/run.py".split())
    selected.update(["abi/tools/coaddress.py", "abi/musl/coaddress-splits.txt", "abi/musl/coaddress-additional.txt", "abi/tools/ABI_SCOPE.md"])
    selected.update("tests/musl-crt/main.c tests/musl-crt/check.sh tests/musl-crt/README.md".split())
    selected.update("tests/relro-main-page-tail/main.c tests/relro-main-page-tail/README.md tests/relro-main-page-tail/check.sh".split())
    selected.update("tests/regex-bytes/README.md tests/regex-bytes/awk.py tests/regex-bytes/busybox.sh tests/regex-bytes/check.sh tests/regex-bytes/fixture.c tests/regex-bytes/negative.sh tests/strtod/SUBTRACT.md".split())
    selected.update({"tests/env/environ-alias.c", "tests/env/environ-alias.sh"})
    selected.update(p.relative_to(ROOT).as_posix() for d in ("tests/sockmark","tests/round-abi","benches/wcsstr-short","tests/ulimit-own","tests/hostent-local","tests/netdb-reference-empty","tests/netdb-busybox","tests/mem-mask-index","tests/mem-copy-through","tests/two-way-budget","tests/selflegacy","tests/caller-shadow","tests/reference-spent","tests/syncfs","tests/open-arguments","benches/erf80","benches/memccpy","benches/trig80-register","tests/pthread-reference-disposition","tests/pointer-return","tests/paths","tests/res-state","tests/pwritev-fallback","tests/sched-reference","tests/isastream","tests/attr-identities","tests/collation-entry") for p in (ROOT/d).glob("*") if p.is_file())
    selected.update({"tests/wcsstr-single/short-window.c","tests/strtod/BITLENGTH.md","tests/strtod/bitlength-negative.sh","tests/strtod/width-check.sh","tests/strtod/width-matrix.c"})
    selected.update(p.relative_to(ROOT).as_posix() for n in ("query-image","nice-self","seek-identity") for p in (ROOT/"tests"/n).glob("*") if p.is_file())
    selected.update({"tests/strtod/ALIGNMENT.md","tests/strtod/alignment-negative.sh"})
    selected.update({"tests/wire-comp/SCOPE.md", "tests/wire-comp/check.sh", "tests/wire-comp/matrix.c", "tests/wire-comp/negative.sh"})
    selected.update({"tests/binary80-proof-controls/check.sh", "tests/fgetln/byte-delimiter.c", "tests/fgetln/byte-delimiter.md", "tests/fgetln/byte-delimiter.sh"})
    selected.update(['abi/tools/missing_by_reference_family.py', 'benches/sqlite-threads/README.md', 'benches/sqlite-threads/bench.c', 'benches/sqlite-threads/evidence.jsonl', 'benches/sqlite-threads/failed-96mib-virtual-preflight.jsonl', 'benches/sqlite-threads/oracle.py', 'benches/sqlite-threads/rss-child.c', 'benches/sqlite-threads/run.py', 'tests/scan-wide-alloc/check.sh', 'tests/scan-wide-alloc/fault.c', 'tests/scan-wide-alloc/fixture.c', 'tests/strftime-l/SCOPE.md', 'tests/strftime-l/check.sh', 'tests/strftime-l/matrix.c', 'tests/strftime-l/negative.sh'])
    selected.update(['tests/intparse/theorem-negative.sh', 'tests/scandir/state-negative.sh', 'tests/scandir/README.md', 'tests/scan-alloc/partial.c', 'docs/compatibility-and-measurement.md', 'benches/sqlite/s26-evidence.jsonl'])
    selected.update(["tests/ether/reference-empty.c", "tests/ether/reference-empty.sh"])
    selected.update({"tests/sort-search/address-negative.sh", "tests/sort-search/ADDRESS.md"})
    selected.update({"tests/sort-search/heap-build-negative.sh","tests/sort-search/HEAP_BUILD.md","tests/sort-search/TOTAL_CALLS.md","tests/sort-search/total-calls.c","tests/sort-search/total-calls.sh","tests/sort-search/total-calls-negative.sh","tests/sort-search/floyd-budget-negative.sh", "tests/sort-search/floyd-budget-check.sh", "tests/sort-search/FLOYD_BUDGET.md"})
    selected.update({"tests/strtod/BINARY80_EDGES.md","tests/strtod/REDUCED_PC.md", "tests/strtod/X87_PLAN.md", "tests/mem-copy-through/README.md"})
    selected.update("tests/utmp/fixture.c tests/utmp/check.sh tests/utmp/symbols.py crates/velc-accounts/LICENSE-UTMP-MUSL".split())
    selected.update(['tests/ether/README.md', 'tests/ether/check.sh', 'tests/ether/fixture.c', 'tests/ether/proof-negative.sh', 'tests/math-scale32/negative.sh', 'tests/math-scale32/oracle.py', 'tests/math-scale32/parity.sh', 'tests/math-scale32/strict.c'])
    selected.update("tests/nproc-applet/README.md tests/nproc-applet/check.py tests/nproc-applet/fixture.c tests/sysinfo-native/check.sh tests/sysinfo-native/smoke.c tests/sysinfo-native/sdk.c tests/lcg48/SCOPE.md tests/lcg48/check.sh tests/lcg48/negative.sh tests/lcg48/smoke.c".split())
    selected.update("tests/protected-functions/README.md tests/protected-functions/check.sh tests/protected-functions/gabi-test.sh tests/protected-functions/app.c tests/protected-functions/leaf.c".split())
    selected.update(['tests/math-clog/README.md', 'tests/math-clog/oracle.py', 'tests/math-clog/parity.sh', 'tests/math-clog/strict.c'])
    selected.update(['tests/wide-scan-alloc/check.sh', 'tests/wide-scan-alloc/fault.c', 'tests/wide-scan-alloc/fixture.c'])
    selected.update(p.relative_to(ROOT).as_posix() for n in ("record-lock","getdate-ftime") for p in (ROOT/"tests"/n).iterdir() if p.is_file())
    selected.update(['tests/close-detach/README.md', 'tests/close-detach/check.sh', 'tests/close-detach/fixture.c'])
    selected.update(p.relative_to(ROOT).as_posix() for n in ("cancel-tcb","nan") for p in (ROOT/"tests"/n).iterdir() if p.is_file())
    selected.update(["docs/baselines/musl-x86_64-gaps-760cf9b.json","docs/release-criteria.md"])
    selected.update(p.relative_to(ROOT).as_posix() for n in ("hex-tiny","gnu-make","xstat","cvt","renameat2","fmtmsg","wire-records","account-output","math-fma64","cancel-tcb") for p in (ROOT/"tests"/n).glob("*") if p.is_file())
    selected.update({"docs/reproduce-release.md","tests/release-replay/smoke.py","tests/release-replay/runner.py","tools/reproduce_release.py"})
    selected.update({"tests/civil/THEOREM.md","tests/civil/proof-negative.sh","tests/sort-search/floyd-negative.sh",
                     "tests/sort-search/entry.rs"})
    selected.update(p.relative_to(ROOT).as_posix() for component in ("floyd","bzip2") for p in (ROOT/"benches"/component).iterdir() if p.is_file())
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/printable-long").iterdir() if p.is_file())
    selected.update(['tests/host-error/check.sh', 'tests/host-error/fixture.c'])
    selected.update(['crates/velc-math/LICENSE-FMA64-MUSL', 'crates/velc-math/UPSTREAM-FMA64-SHA256', 'tests/math-fma64/README.md', 'tests/math-fma64/negative.sh', 'tests/math-fma64/oracle.py', 'tests/math-fma64/parity.sh', 'tests/math-fma64/strict.c'])
    selected.update(['tests/psignal/check.sh', 'tests/psignal/fixture.c'])
    selected.update(['tests/scan-count/check.sh', 'tests/scan-count/fixture.c'])
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/current-dir-name").iterdir() if p.is_file())
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/realloc-pages").iterdir() if p.is_file())
    selected.update({"verification/mutation_receipts.py","verification/mutation-owners.tsv","tests/release-replay/mutation_receipts.py"})
    selected.update({"tests/strtod/APPEND.md","tests/strtod/append-negative.sh"})
    selected.update({"verification/symbol_origins.py", "tests/release-replay/symbol_origins.py", "tests/fgetln/batch.c", "tests/fgetln/batch-fault.c"})
    selected.update({"tools/package_sdk.py","docs/SDK-BUNDLE.md","tests/sdk-package/check.py"})
    selected.update({"tests/signal/xsi.c","tests/signal/xsi-check.sh","tests/signal/xsi-negative.sh","tests/strtod/DIVFIVE.md","tests/strtod/divfive-cases.py","tests/strtod/divfive-matrix.c","tests/strtod/divfive-check.sh","tests/strtod/divfive-negative.sh"})
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/cancel-lease").iterdir() if p.is_file())
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/cancel-public").iterdir() if p.is_file())
    selected.update(["tests/cancel-join/check.sh", "tests/cancel-join/fixture.c"])
    selected.update("tests/intparse/address.sh tests/intparse/address.py tests/intparse/address.c tests/intparse/ADDRESS.md".split())
    selected.update(p.relative_to(ROOT).as_posix() for directory in ("tests/printf-errno","tests/syslog-private","tests/byteorder") for p in (ROOT/directory).iterdir() if p.is_file())
    selected.update(["tests/strtod/quotient-negative.sh","tests/strtod/QUOTIENT_STEP.md"])
    selected.update(["tests/integer/scalar.c","tests/integer/scalar.sh","tests/integer/scalar-negative.sh","tests/strtod/quotient-loop-negative.sh","tests/strtod/QUOTIENT_LOOP.md"])
    selected.update(p.relative_to(ROOT).as_posix() for directory in ("tests/wcsstr-single","tests/usershell","benches/wcsstr-single","benches/first-set-bit") for p in (ROOT/directory).iterdir() if p.is_file())
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"tests/fgets-batch").iterdir() if p.is_file())
    selected.add("verification/stage_sources.sh")
    selected.add("tests/default-stdio/pty-marker.h")
    selected.update(["tests/aarch64/threads/run.py", "tests/aarch64/threads/cookie_lock.c"])
    selected.update(p.relative_to(ROOT).as_posix() for d in ("bounded", "liveness", "orders", "real-math")
                    for p in (ROOT / "verification" / d).rglob("*")
                    if p.is_file() and not {"target", "__pycache__"} & set(p.parts))
    selected.update(f"verification/{n}.py" for n in ("bounded", "liveness", "orders"))
    selected.update({"tests/strtod/COMPACT_NUMERATOR.md","tests/strtod/compact-numerator-negative.sh"})
    selected.update(p.relative_to(ROOT).as_posix() for p in (ROOT/"benches/fgets-batch").iterdir() if p.is_file())

    result = {}
    for rel in sorted(selected):
        p = ROOT / rel
        if not p.is_file() or p.is_symlink() or not p.resolve().is_relative_to(ROOT):
            raise ValueError(f"missing or external source {rel}")
        result[rel] = p.read_bytes()
    return result


def inspect(path, data):
    result = {"sha256": sha256(data).hexdigest()}
    if not path.endswith(".rs"):
        return result
    source = re.sub(r"//[^\n]*", "", data.decode())
    if path.startswith("verification/bounded/"):
        # A harness says with these for which inputs it holds.
        source, conditions = re.subn(r"\bkani::assume\(", "condition(", source)
        if conditions:
            result["harness_conditions"] = conditions
    if path == "crates/velc-base/src/contracts.rs":
        # The caller's side of an entry; verification/contracts.py finds the other side.
        source, assumed = re.subn(r"pub assume_specification\[ \$name \]", "", source)
        result["assumed_from_entries"] = assumed
    if UNREVIEWED.search(source):
        raise ValueError(f"new proof bypass or assumption in {path}")
    source, loops = re.subn(r"#\[verifier::loop_isolation\(false\)\]\s*(?=fn (?:" + OPEN_LOOPS.get(path, "(?!)") + r")[<(])", "", source)
    if loops:
        result["open_loops"] = loops
    # The strict choice for a type parameter, which trusts nothing.
    source = re.sub(r"#\[verifier::reject_recursive_types\(\w+\)\]\s*", "", source)
    linked = []
    bodies = []
    markers = list(ATTR.finditer(source))
    if len(markers) != len(re.findall(r"#\s*\[\s*verifier\s*::", source)):
        raise ValueError(f"unknown verifier attribute syntax in {path}")
    atomic = []
    endless = []
    limits = {}
    for match in markers:
        kind = match[1]
        tail = source[match.end():].lstrip()
        if kind == "rlimit" and match[2]:
            declaration = DECL.match(re.sub(r"^(?:#\[[^\]]+\]\s*)+", "", tail))
            if declaration is None or declaration[1] in limits:
                raise ValueError(f"invalid resource limit in {path}")
            limits[declaration[1]] = int(match[2])
            continue
        if match[2]:
            raise ValueError(f"unexpected verifier attribute argument in {path}")
        if kind == "exec_allows_no_decreases_clause":
            declaration = DECL.match(tail)
            if declaration is None:
                raise ValueError(f"unsupported liveness exemption in {path}")
            endless.append(declaration[1])
            continue
        if kind == "atomic":
            # One atomic step for an open invariant. Verus cannot check this
            # of a trusted body, and refuses the marker's use on others.
            declaration = DECL.match(re.sub(r"^(?:#\[[^\]]+\]\s*)+", "", tail))
            if declaration is None or not re.search(r"#\[verifier::external_body\]\s*$", source[:match.start()]):
                raise ValueError(f"atomic step without a trusted body in {path}")
            atomic.append(declaration[1])
            continue
        if kind == "opaque":
            declaration = re.match(r"spec fn (\w+)\(", tail)
            if declaration is None or declaration[1] not in OPAQUE_SPECS.get(path, ()):
                raise ValueError(f"unreviewed opaque specification in {path}")
            result.setdefault("opaque_specs", []).append(declaration[1])
            continue
        if kind == "type_invariant":
            # Verus checks it of every value and after every change of one, so
            # it assumes nothing. The name is recorded for the reviewer.
            declaration = re.match(r"spec fn (\w+)\(self\) -> bool \{", tail)
            if declaration is None:
                raise ValueError(f"unsupported type invariant in {path}")
            result.setdefault("type_invariants", []).append(declaration[1])
            continue
        if kind == "prophetic":
            # It may name what a borrow will end with, so Verus refuses it in proofs of
            # termination and in ghost state. The mark only takes uses away.
            declaration = re.match(r"(?:#\[inline\(always\)\]\s*)?(?:open\(super\) )?spec fn (\w+)\(", tail)
            if path == "crates/velc-wait/src/normal.rs":
                declaration = re.match(r"pub\(super\) open spec fn (rejects|allowed)\(", tail)
            if declaration is None:
                raise ValueError(f"unsupported prophetic marker in {path}")
            result.setdefault("prophetic", []).append(declaration[1])
            continue
        if kind == "external_type_specification":
            name, declaration = NAMED_TYPES.get(path, ("", "(?!)"))
            if not re.match(declaration, tail):
                raise ValueError(f"unreviewed type specification in {path}")
            result["external_type"] = name
            continue
        if kind == "external_derive":
            # Clone and Copy of a type that only trusted bodies look into.
            if path != "crates/velc-strftime/src/standalone.rs" or not re.match(
                    r"#\[verifier::external_body\]\s*struct Key\(&'static CStr\);", tail):
                raise ValueError(f"unreviewed derived code in {path}")
            continue
        if kind == "assume_unsupported_attributes":
            first, tail = tail.split("\n", 1)
            if path in ("crates/velc-string/src/lib.rs", "crates/velc-string/src/compatibility.rs", "crates/velc-string/src/extended.rs", "crates/velc-string/src/wide.rs", "crates/velc-mem/src/extra.rs"):
                tail = tail.lstrip()
                section = re.match(r'#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*', tail)
                if section:
                    tail = tail[section.end():]
                decl = DECL.match(tail)
                if not decl:
                    raise ValueError(f"missing scan declaration in {path}")
                name = decl[1]
                if (section[1] if section else "") != (name if name in ("index", "strcoll", "wcscoll") else ""):
                    raise ValueError(f"unexpected scan section in {path}: {name}")
                attr = f'export_name = "__{name}"' if name in ("strchrnul", "strcoll_l", "strxfrm_l", "stpcpy", "stpncpy", "memrchr", "wcscoll_l", "wcsxfrm_l") else "no_mangle"
                if first.strip() != f"#[cfg_attr(not(test), unsafe({attr}))]":
                    raise ValueError(f"unexpected scan marking in {path}: {name}")
            elif first.strip() not in {
                "#[unsafe(no_mangle)]", "#[cfg_attr(not(test), unsafe(no_mangle))]",
                '#[unsafe(export_name = "__velc_stream_contended")]',
                '#[unsafe(export_name = "__velc_stream_enter")]',
                '#[unsafe(export_name = "__velc_stream_leave")]',
                '#[unsafe(export_name = "__velc_stream_kernel_tid")]',
                '#[unsafe(export_name = "__velc_malloc")]',
                '#[cfg_attr(not(test), unsafe(export_name = "__velc_free"))]',
                '#[unsafe(export_name = "__velc_realloc")]',
                '#[cfg_attr(not(test), unsafe(export_name = "__velc_malloc_usable_size"))]',
            }:
                raise ValueError(f"unexpected linker attribute in {path}: {first}")
            if path == "crates/velc-intparse/src/standalone.rs" and tail.startswith(('pub unsafe extern "C" fn a64l(', 'pub extern "C" fn l64a(')):
                if first.strip() != "#[unsafe(no_mangle)]":
                    raise ValueError(f"unexpected printable-long entry marking in {path}")
            elif path in (
                "crates/velc-accounts/src/reference_empty.rs", "crates/velc-accounts/src/utmp.rs",
                "crates/velc-netdb/src/reference_empty.rs",
                "crates/velc-intparse/src/standalone.rs", "crates/velc-wintparse/src/standalone.rs",
                "crates/velc-wait/src/c11.rs", "crates/velc-wait/src/standalone.rs",
            ) or (path == "crates/velc-c/src/pthread.rs" and not re.match(r'\s*pub extern "C" fn pthread_(?:\w+_(?:get|set)\w+|rwlockattr_init)\(', tail)):
                m = re.match(r'\s*#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*', tail)
                decl = DECL.match(tail[m.end():]) if m else None
                if first.strip() != "#[unsafe(no_mangle)]" or not decl or m[1] != decl[1]:
                    raise ValueError(f"unexpected entry section/name in {path}")
                tail = tail[m.end():]
            if path in ("crates/velc-net_unit/src/ip.rs", "crates/velc-net_unit/src/ether.rs"):
                section = r'unsafe\(link_section = "\.text\.velc\.(\w+)"\)'
                if path.endswith("/ip.rs"):
                    section = rf'cfg_attr\(not\(test\), {section}\)'
                m = re.match(rf'\s*#\[{section}\]\s*', tail)
                decl = DECL.match(tail[m.end():]) if m else None
                if first.strip() != "#[cfg_attr(not(test), unsafe(no_mangle))]" or not decl or m[1] != decl[1]:
                    raise ValueError(f"unexpected entry section/name in {path}")
                tail = tail[m.end():]
            if path in ("crates/velc-math/src/rounding.rs", "crates/velc-math/src/rounding_aarch64.rs"):
                m = re.match(r'\s*#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*', tail)
                decl = DECL.match(tail[m.end():]) if m else None
                if first.strip() != "#[cfg_attr(not(test), unsafe(no_mangle))]" or not decl or m[1] != decl[1]:
                    raise ValueError(f"unexpected rounding entry section/name in {path}")
                tail = tail[m.end():]
            if path == "crates/velc-stdio/src/streams.rs" and tail.lstrip().startswith("#[unsafe(link_section"):
                m = re.match(r'\s*#\[unsafe\(link_section = "\.text\.(getc_unlocked|getc|putc)"\)\]\s*', tail)
                decl = DECL.match(tail[m.end():]) if m else None
                if first.strip() != "#[unsafe(no_mangle)]" or not decl or decl[1] != m[1]:
                    raise ValueError(f"unexpected entry section/name in {path}")
                tail = tail[m.end():]
            if path in ("crates/velc-integer/src/lib.rs", "crates/velc-spawn/src/standalone.rs"):
                names = ({"posix_spawnattr_getschedparam", "posix_spawnattr_setschedparam", "posix_spawnattr_getschedpolicy"}
                         if "velc-spawn" in path else {"labs","llabs","imaxabs","ldiv","lldiv","imaxdiv","ffsl","ffsll"})
                m = re.match(r'\s*#\[unsafe\(link_section = "\.text\.velc\.(\w+)"\)\]\s*', tail)
                decl = DECL.match(tail[m.end():] if m else tail.lstrip())
                if not decl or ((decl[1] in names) != bool(m)) or (m and m[1] != decl[1]):
                    raise ValueError(f"unexpected entry section/name in {path}")
                if m:
                    tail=tail[m.end():]
            destination = linked
        elif kind == "external_body":
            tail = re.sub(r"^(?:#\[[^\]]+\]\s*)+", "", tail)
            types = OPAQUE_TYPES.get(path, ())
            if types and tail.startswith(types):
                result["external_type"] = types if isinstance(types, str) else ", ".join(types)
                continue
            table = re.match(rf"const ({OPAQUE_TABLES.get(path, '(?!)')}):", tail)
            if table:
                bodies.append(table[1])
                continue
            if path in NAMED_TYPES and tail.startswith(f"pub(super) struct {NAMED_TYPES[path][0]}("):
                continue
            destination = bodies
        else:
            raise ValueError(f"unreviewed verifier marker {kind} in {path}")
        declaration = DECL.match(tail.lstrip())
        if not declaration:
            raise ValueError(f"missing reviewed declaration after {kind} in {path}")
        destination.append(declaration[1])
    if sorted(endless) != sorted(ENDLESS.get(path, "").split()):
        raise ValueError(f"unsupported liveness exemption in {path}: {endless}")
    if atomic:
        result["atomic_steps"] = sorted(atomic)
    if endless:
        result["termination_not_claimed"] = sorted(endless)
    if limits != RLIMITS.get(path, {}):
        raise ValueError(f"unexpected resource limits in {path}: {limits}")
    if limits:
        result["resource_limits"] = limits
    if sorted(linked) != sorted(EXPECTED_LINKER_ATTRS.get(path, "").split()):
        raise ValueError(f"unreviewed linker exemption in {path}: {linked}")
    if linked:
        result["linker_only"] = sorted(linked)
    if bodies:
        result["external_bodies"] = sorted(bodies)
    if instances := len(re.findall(r"(?:Ghost|Tracked)\s*::\s*assume_new\s*\(", source)):
        result["erased_view_construction_sites"] = instances
    return result


def snapshot(data):
    return {p: inspect(p, d) for p, d in data.items()}


def enforce(snapshot_data, pinned):
    changes = sorted(k for k in set(snapshot_data) | set(pinned)
                     if pinned.get(k) != snapshot_data.get(k))
    if changes:
        raise ValueError("unreviewed source or build profile: " + ", ".join(changes))


def changes(current, pinned):
    """What a reviewer has to read first: everything that is trusted, and not proved."""
    print(f"files: {len(set(current) - set(pinned))} new, {len(set(pinned) - set(current))} gone, "
          f"{sum(current[p] != pinned[p] for p in set(current) & set(pinned))} changed")
    for kind in ("external_bodies", "external_type", "opaque_spec", "atomic_steps", "termination_not_claimed",
                 "erased_view_construction_sites", "harness_conditions", "assumed_from_entries",
                 "linker_only", "resource_limits"):
        for path in sorted(set(current) | set(pinned)):
            old, new = (side.get(path, {}).get(kind) for side in (pinned, current))
            if isinstance(old or new, list):
                old, new = set(old or []), set(new or [])
                old, new = sorted(old - new), sorted(new - old)
            if old != new:
                print(f"{kind}\t{path}\t-{json.dumps(old)}\t+{json.dumps(new)}")


def negative(data, pinned):
    point = "crates/velc-mem/src/lib.rs"
    trials = [
        (point, b"requires level <= 2, supported(level)", b"requires level <= 2"),
        (point, b"verus! {", b"verus! {\n#[verifier::external]\nfn unchecked_fixture() {}"),
        (point, b"verus! {", b"verus! {\n#[verifier::exec_allows_no_decreases_clause]\npub unsafe fn gather() {}"),
        ("crates/velc-lock/src/word.rs", b"#[verifier::external_body]\n            #[verifier::atomic]",
         b"#[verifier::atomic]"),
        ("tools/build.sh", b"target-cpu=x86-64", b"target-cpu=native"),
        ("crates/velc-mem/src/raw.rs", b"rep movsb", b"rep stosb"),
    ]
    for path, old, new in trials:
        changed = dict(data)
        if old not in data[path]:
            raise ValueError(f"stale negative control: {path}")
        changed[path] = data[path].replace(old, new, 1)
        try:
            enforce(snapshot(changed), pinned)
        except ValueError:
            continue
        raise ValueError(f"control was accepted: {path}")
    print("PASS review controls: changed external contract, verifier skip, endless loop, atomic step, CPU profile, changed raw instruction")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--preview", action="store_true",
                        help="print a candidate for human review; never writes or approves the pin")
    parser.add_argument("--changes", action="store_true",
                        help="list what is trusted now and was not approved, and the reverse")
    parser.add_argument("--negative", action="store_true")
    args = parser.parse_args()
    data = files()
    current = snapshot(data)
    if args.preview:
        print(json.dumps(current, indent=2, sort_keys=True))
        return
    pinned = json.loads(PIN.read_text())
    if args.changes:
        changes(current, pinned)
        return
    enforce(current, pinned)
    if args.negative:
        negative(data, pinned)
    print(f"PASS review: {len(current)} pinned source and profile files; "
          f"{sum(len(r.get('external_bodies', [])) for r in current.values())} external bodies")


if __name__ == "__main__":
    try:
        main()
    except ValueError as exc:
        raise SystemExit(str(exc))
