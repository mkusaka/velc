#!/usr/bin/env python3
"""Independent LP64 header probe. Never link a host, musl or candidate libc."""
import argparse
import bisect
import os
import json
from pathlib import Path
import re
import struct
import subprocess

# Public user-facing declarations are distinct from ELF-internal names,
# process-startup hooks and ABI aliases not declared by reference headers.
INTERNAL = set("""
__tls_get_addr __newlocale __duplocale __freelocale __uselocale __nl_langinfo __nl_langinfo_l
__fgetwc_unlocked __fputwc_unlocked __isoc99_sscanf __isoc99_vsscanf __isoc99_scanf __isoc99_fscanf __isoc99_vscanf __isoc99_vfscanf __timezone __tzname __daylight __getdelim __setjmp __sigsetjmp __cxa_atexit __cxa_finalize __environ __getauxval __optpos __optreset __posix_getopt
__stack_chk_fail __stack_chk_guard __strcasecmp_l __strcoll_l __strerror_l __strncasecmp_l
__strtod_l __strtof_l __strtold_l __strtoimax_internal __strtol_internal __strtoll_internal __strtoul_internal
__strtoull_internal __strtoumax_internal __strxfrm_l __sysv_signal __xpg_strerror_r __xpg_basename _environ
""".split()) | {"__" + n + "_l" for n in """
isalnum isalpha isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper
isxdigit tolower toupper""".split()}

# Public weak POSIX names are type-checked against musl headers. Their internal
# strong aliases are ELF implementation names, not C declarations.
# Compatibility ELF names, not declarations in the pinned musl public headers.
# Their public frontend declarations remain mandatory. SDK check.sh separately
# requires identical symbol addresses/bindings in both live shared objects.
WIDE_SCAN_FRONTENDS = ("wscanf","fwscanf","swscanf","vwscanf","vfwscanf","vswscanf")
INTERNAL |= {"__isoc99_"+name for name in WIDE_SCAN_FRONTENDS}
ELF_ONLY_PAIRS={"fpurge":"__fpurge","__wcsftime_l":"wcsftime_l"}
INTERNAL |= set(ELF_ONLY_PAIRS)
INTERNAL |= {"_IO_getc", "_IO_putc", "_IO_getc_unlocked", "_IO_putc_unlocked",
             "_IO_feof_unlocked", "_IO_ferror_unlocked", "__uflow", "__overflow"}
ELF_ONLY_OBJECTS = {
    "__signgam": "signgam",
    "___environ": "environ",
    "__progname": "program_invocation_short_name",
    "__progname_full": "program_invocation_name",
}
INTERNAL |= set(ELF_ONLY_OBJECTS)
INTERNAL.add("h_errno")  # The public header exposes the accessor macro instead.
# These ABI compatibility entrypoints have no public C prototypes in
# musl v1.2.6; their real table data, bindings, and RELRO are tested
# separately by tests/ctypeloc.
# The pinned crt1 calls __libc_start_main; neither installed SDK declares it.
ELF_ONLY_FUNCTIONS = {"_init", "_fini", "__libc_start_main", "__ctype_b_loc", "__ctype_tolower_loc", "__ctype_toupper_loc"}
# Compatibility symbols without prototypes in either public header set.
ELF_ONLY_FUNCTIONS |= {"__xstat","__lxstat","__fxstat","__fxstatat","__xmknod","__xmknodat"}
ELF_ONLY_FUNCTIONS.add("__lgammal_r")  # Strong ELF alias; the public header declares lgammal_r.
# Static-only implementation helper; the pinned installed headers do not declare it.
ELF_ONLY_FUNCTIONS.add("__fmodeflags")
ELF_ONLY_FUNCTIONS |= {"__month_to_secs", "__year_to_secs"}  # Archive ABI only; deliberately no installed declarations.
ELF_ONLY_FUNCTIONS |= {"__mo_lookup", "__gettextdomain"}  # Separate reference archive implementation members.
# Native Linux calls without a prototype in either pinned SDK.
ELF_ONLY_FUNCTIONS |= {"capget", "capset", "delete_module", "init_module", "pivot_root"}
# Declared only before C11, and these checks compile as C11.
ELF_ONLY_FUNCTIONS.add("gets")
# Private static ABI entry points have no public declaration and are not
# dynamic exports. arch_prctl is different: it is a real dynamic ABI name,
# but the pinned installed SDK exposes only its syscall-number macros.
S92_STATIC_ELF_ONLY = frozenset({
    "__crypt_md5", "__crypt_sha256", "__crypt_sha512", "__unmapself",
})
S92_DYNAMIC_ELF_ONLY = frozenset({"arch_prctl"})
S92_DECLARED = frozenset({"prctl", "personality", "adjtimex", "clock_adjtime"})
S92_ELF_ONLY = S92_STATIC_ELF_ONLY | S92_DYNAMIC_ELF_ONLY
ELF_ONLY_FUNCTIONS |= S92_ELF_ONLY
INTERNAL |= ELF_ONLY_FUNCTIONS

WIDE_ALIASES = {n+"_l" for n in """iswalnum iswalpha iswblank iswcntrl iswctype iswdigit iswgraph iswlower iswprint iswpunct iswspace iswupper iswxdigit towctrans towlower towupper wctrans wctype wcscoll wcsxfrm""".split()}
INTERNAL |= {"__"+n for n in WIDE_ALIASES}

SCALARS = """
char16_t char32_t iconv_t nl_catd reclen_t msgqnum_t msglen_t cc_t speed_t tcflag_t eventfd_t epoll_data_t
jmp_buf sigjmp_buf fd_mask fd_set size_t ssize_t ptrdiff_t wchar_t wint_t mbstate_t fenv_t fexcept_t fpos_t idtype_t id_t max_align_t va_list intmax_t uintmax_t intptr_t uintptr_t
off_t dev_t ino_t nlink_t mode_t uid_t gid_t pid_t time_t clockid_t clock_t suseconds_t
blksize_t blkcnt_t fsblkcnt_t fsfilcnt_t timer_t useconds_t key_t locale_t nfds_t
sig_atomic_t sigset_t stack_t siginfo_t pthread_rwlock_t pthread_rwlockattr_t pthread_t pthread_attr_t pthread_cond_t pthread_mutex_t pthread_mutexattr_t pthread_barrier_t
pthread_condattr_t pthread_barrierattr_t pthread_once_t pthread_key_t pthread_spinlock_t sem_t thrd_t once_flag tss_t mtx_t cnd_t cpu_set_t posix_spawnattr_t posix_spawn_file_actions_t rlim_t nl_item
ns_sect ns_flag ns_type ns_class Elf64_Half Elf64_Word Elf64_Sword Elf64_Xword Elf64_Sxword Elf64_Addr Elf64_Off
sa_family_t socklen_t in_port_t in_addr_t
""".split() + [
    f"{sign}int{variation}{width}_t" for width in (8,16,32,64)
    for sign in ("", "u") for variation in ("", "_least", "_fast")
]
RECORDS = {
    "struct spwd": "sp_namp sp_pwdp sp_lstchg sp_min sp_max sp_warn sp_inact sp_expire sp_flag",
    "struct utmpx": ("ut_type __ut_pad1 ut_pid ut_line ut_id ut_user ut_host ut_exit "
                     "ut_exit.__e_termination ut_exit.__e_exit ut_session __ut_pad2 ut_tv ut_addr_v6 __unused"),
    "struct lastlog": "ll_time ll_line ll_host",
    "ns_msg": "_msg _eom _id _flags _counts _sections _sect _rrnum _msg_ptr",
    "ns_rr": "name type rr_class ttl rdlength rdata",
    "struct _ns_flagdata": "mask shift",
    "struct posix_dent": "d_ino d_off d_reclen d_type",
    "glob_t": "gl_pathc gl_pathv gl_offs __dummy1 __dummy2",
    "struct ipc_perm": "key uid gid cuid cgid mode seq",
    "struct msqid_ds": "msg_perm msg_stime msg_rtime msg_ctime msg_cbytes msg_qnum msg_qbytes msg_lspid msg_lrpid",
    "struct msgbuf": "mtype mtext",
    "struct semid_ds": "sem_perm sem_otime sem_ctime sem_nsems",
    "struct sembuf": "sem_num sem_op sem_flg",
    "struct shmid_ds": "shm_perm shm_segsz shm_atime shm_dtime shm_ctime shm_cpid shm_lpid shm_nattch",
    "struct termios": "c_iflag c_oflag c_cflag c_lflag c_line c_cc __c_ispeed __c_ospeed",
    "struct winsize": "ws_row ws_col ws_xpixel ws_ypixel",
    "struct addrinfo": "ai_flags ai_family ai_socktype ai_protocol ai_addrlen ai_addr ai_canonname ai_next",
    "struct itimerspec": "it_interval it_value",
    "epoll_data_t": "ptr fd u32 u64",
    "struct epoll_event": "events data",
    "struct epoll_params":"busy_poll_usecs busy_poll_budget prefer_busy_poll __pad",
    "posix_spawnattr_t": "__flags __pgrp __def __mask __prio __pol __fn __pad",
    "posix_spawn_file_actions_t": "__actions",
    "fenv_t": "__status_word __mxcsr",
    "struct passwd": "pw_name pw_passwd pw_uid pw_gid pw_gecos pw_dir pw_shell",
    "struct group": "gr_name gr_passwd gr_gid gr_mem",
    "struct sched_param": "sched_priority",
    "struct rlimit": "rlim_cur rlim_max",
    "struct link_map": "l_addr l_name l_ld l_next l_prev",
    "Elf64_Dyn": "d_tag d_un.d_val d_un.d_ptr",
    "struct lconv": ("decimal_point thousands_sep grouping int_curr_symbol currency_symbol mon_decimal_point "
                     "mon_thousands_sep mon_grouping positive_sign negative_sign int_frac_digits frac_digits "
                     "p_cs_precedes p_sep_by_space n_cs_precedes n_sep_by_space p_sign_posn n_sign_posn "
                     "int_p_cs_precedes int_p_sep_by_space int_n_cs_precedes int_n_sep_by_space int_p_sign_posn int_n_sign_posn"),
    "struct rusage": ("ru_utime ru_stime ru_maxrss ru_ixrss ru_idrss ru_isrss ru_minflt ru_majflt "
                      "ru_nswap ru_inblock ru_oublock ru_msgsnd ru_msgrcv ru_nsignals ru_nvcsw ru_nivcsw"),
    "struct __jmp_buf_tag": "__jb __fl __ss",
    "struct tm": "tm_sec tm_min tm_hour tm_mday tm_mon tm_year tm_wday tm_yday tm_isdst tm_gmtoff tm_zone",
    "struct utimbuf": "actime modtime",
    "struct msghdr": "msg_name msg_namelen msg_iov msg_iovlen msg_control msg_controllen msg_flags",
    "struct cmsghdr": "cmsg_len cmsg_level cmsg_type",
    "struct mmsghdr": "msg_hdr msg_len",
    "struct iovec": "iov_base iov_len",
    "fd_set": "fds_bits",
    "div_t": "quot rem",
    "ldiv_t": "quot rem",
    "lldiv_t": "quot rem",
    "imaxdiv_t": "quot rem",
    "struct timespec": "tv_sec tv_nsec",
    "struct timeb": "time millitm timezone dstflag",
    "struct itimerval": "it_interval it_value",
    "struct utsname": "sysname nodename release version machine domainname",
    "struct timeval": "tv_sec tv_usec",
    "struct ntptimeval": "time time.tv_sec time.tv_usec maxerror esterror",
    "struct timex": ("modes offset freq maxerror esterror status constant precision tolerance "
                     "time time.tv_sec time.tv_usec tick ppsfreq jitter shift stabil jitcnt "
                     "calcnt errcnt stbcnt tai __padding"),
    "struct stat": ("st_dev st_ino st_nlink st_mode st_uid st_gid st_rdev st_size "
                    "st_blksize st_blocks st_atim st_mtim st_ctim"),
    "struct dirent": "d_ino d_off d_reclen d_type d_name",
    "struct flock": "l_type l_whence l_start l_len l_pid",
    "struct pollfd": "fd events revents",
    "struct winsize": "ws_row ws_col ws_xpixel ws_ypixel",
    "struct option": "name has_arg flag val",
    "struct sigaction": "sa_handler sa_sigaction sa_mask sa_flags sa_restorer",
    "union sigval": "sival_int sival_ptr",
    "stack_t": "ss_sp ss_flags ss_size",
    "siginfo_t": ("si_signo si_errno si_code si_pid si_uid si_status si_utime si_stime "
                  "si_value si_ptr si_int si_addr si_addr_lsb si_lower si_upper si_pkey "
                  "si_band si_fd si_call_addr si_syscall si_arch si_timerid si_overrun"),
    "Elf64_Phdr": "p_type p_flags p_offset p_vaddr p_paddr p_filesz p_memsz p_align",
    "Elf64_auxv_t": "a_type a_un.a_val",
    "struct dl_phdr_info": ("dlpi_addr dlpi_name dlpi_phdr dlpi_phnum dlpi_adds dlpi_subs "
                            "dlpi_tls_modid dlpi_tls_data"),
    "Dl_info": "dli_fname dli_fbase dli_sname dli_saddr",
    "struct sockaddr": "sa_family sa_data",
    "struct sockaddr_storage": "ss_family",
    "struct sockaddr_un": "sun_family sun_path",
    "struct linger": "l_onoff l_linger",
    "struct in_addr": "s_addr",
    "struct in6_addr": "s6_addr",
    "struct sockaddr_in": "sin_family sin_port sin_addr sin_zero",
    "struct sockaddr_in6": "sin6_family sin6_port sin6_flowinfo sin6_addr sin6_scope_id"
}

def compile_source(include, code, *extra, cxx=False, expect_failure=False):
    cmd = (["c++", "-std=c++17", "-nostdinc++", "-x", "c++"] if cxx else
           ["cc", "-std=c11", "-x", "c"]) + [
        "-D_GNU_SOURCE", "-nostdinc", "-isystem", str(include), "-ffreestanding",
        "-fno-builtin", "-fno-pie", "-Wall", "-Wextra", "-Werror", *extra, "-"
    ]
    result = subprocess.run(cmd, text=True, input=code, capture_output=True)
    if expect_failure:
        if not result.returncode or "conflicting types" not in result.stderr:
            raise ValueError("prototype drift control missed or unrelated compiler failure: " + result.stderr)
    elif result.returncode:
        raise ValueError("failed header compile: " + " ".join(cmd) + "\n" + result.stderr)
    return result.stdout


def s92_sdk_scope(symbols, internal):
    missing = (S92_ELF_ONLY | S92_DECLARED) - symbols
    if missing:
        raise ValueError("missing required S92 archive inventory: " + ", ".join(sorted(missing)))
    exempted = S92_DECLARED & internal
    if exempted:
        raise ValueError("required S92 declaration misclassified as ELF-only: " + ", ".join(sorted(exempted)))


def s92_no_declarations(include, imports, side):
    # A callable name or exact-name macro is forbidden. A reference to a
    # SYS_/__NR_ macro is not a public declaration and is left alone.
    macros = "".join(f"#ifdef {name}\n#error unexpected public macro {name}\n#endif\n"
                     for name in sorted(S92_ELF_ONLY))
    original_imports = imports
    cpp_headers = ("crypt.h", "pthread.h", "sys/prctl.h", "sys/syscall.h", "sys/personality.h", "sys/timex.h")
    cpp_imports = "".join(f"#if __has_include(<{name}>)\n#include <{name}>\n#endif\n"
                          for name in cpp_headers)
    for cpp in (False, True):
        imports = cpp_imports if cpp else original_imports
        compile_source(include, imports + macros, "-fsyntax-only", cxx=cpp)
        for name in sorted(S92_ELF_ONLY):
            cmd = (["c++", "-std=c++17", "-nostdinc++", "-x", "c++"] if cpp else
                   ["cc", "-std=c11", "-x", "c"]) + [
                "-D_GNU_SOURCE", "-nostdinc", "-isystem", str(include), "-ffreestanding",
                "-fno-builtin", "-Wall", "-Wextra", "-Werror", "-fsyntax-only",
                "-fdiagnostics-color=never", "-"
            ]
            probe_line = (imports + macros).count("\n") + 1
            probe = f"typedef __typeof__(&{name}) sdk_forbidden_t;\n"
            run = subprocess.run(cmd, text=True, input=imports + macros + probe,
                                 capture_output=True, env={**os.environ, "LC_ALL": "C"})
            errors = [line for line in run.stderr.splitlines() if ": error:" in line]
            if run.returncode != 1 or len(errors) != 1 or not re.match(
                rf"<stdin>:{probe_line}:\d+: error: .*\b{re.escape(name)}\b.*(?:undeclared|not declared)",
                errors[0],
            ):
                raise ValueError(f"{side}: unexpected result for forbidden SDK declaration {name}: "
                                 + run.stderr)


def declarations(include, reference, imports, names):
    source = compile_source(include, imports, "-E", "-P")
    declared = {}
    for line in source.splitlines():
        if not line.strip().endswith(";") or "{" in line or "}" in line:
            continue
        if line.startswith("extern "):
            pattern = r"\b([A-Za-z_]\w*)\s*(?:\[\s*\d*\s*\])?\s*;"
        else:
            pattern = r"\b([A-Za-z_]\w*)\s*\("
        for name in re.findall(pattern, line):
            if name not in names:
                continue
            if name in declared and line != declared[name]:
                raise ValueError(f"inconsistent candidate declarations for {name}")
            declared[name] = line
    if declared.keys() != names:
        raise ValueError(f"missing candidate declarations {sorted(names - declared.keys())}")
    # Do not let a candidate redeclaration supply a missing reference symbol:
    # every address is looked up in its native headers before the new declarations.
    before = imports + "".join(
        f"#undef {name}\ntypedef __typeof__(&{name}) check_{name}_t;\n" for name in sorted(names)
    )
    compile_source(reference, before + "\n".join(declared.values()), "-fsyntax-only")
    compile_source(reference, before + "int malloc(unsigned);\n", "-fsyntax-only", expect_failure=True)
    return sorted(declared)


# These aliases expand to string literals, not integer-valued addresses.
# Emit their full text in the string section; invalid or unequal expansions
# still fail on compile or comparison. Numeric relocations remain forbidden.
UTMP_STRINGS = {"_PATH_UTMP", "_PATH_WTMP", "UTMP_FILE", "WTMP_FILE", "UTMP_FILENAME", "WTMP_FILENAME"}


def pinned_constants():
    manifest = json.loads(Path(__file__).with_name("required-reference-constants.json").read_text())
    assert manifest["musl_commit"] == "9fa28ece75d8a2191de7c5bb53bed224c5947417"
    required = manifest["headers"]
    names = set()
    for header, definitions in required.items():
        assert re.fullmatch(r"[a-z]+\.h", header) and definitions
        for name, value in definitions.items():
            assert re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name) and name not in names
            assert type(value) is int
            names.add(name)
    return required


def verify_pinned_constants(include, reference, required):
    # Isolate the owning header: transitive declarations from the other SDK
    # headers may not supply a missing definition. Force the same independently
    # known set for candidate and reference, including mixed-case L_tmpnam.
    for header, definitions in required.items():
        for cxx in (False, True):
            prefix = f"#include <{header}>\n"
            if cxx:
                prefix += "template<class T> constexpr bool is_sdk_int = false;\n"
                prefix += "template<> constexpr bool is_sdk_int<int> = true;\n"
            expr=[]
            for name, value in definitions.items():
                expr.append((f"static_assert(is_sdk_int<decltype({name})> && ({name})=={value});\n" if cxx
                             else f'_Static_assert(_Generic(({name}), int:1, default:0) && ({name})=={value}, "{name}");\n'))
            for profile in ((), ("-U_GNU_SOURCE", "-D_XOPEN_SOURCE=700")):
                for headers in (reference, include):
                    compile_source(headers, prefix+"".join(expr), *profile, "-fsyntax-only", cxx=cxx)
    print(f"PASS independently pinned SDK constants: {sum(map(len, required.values()))} exact values and int types (musl and velc, C/C++)")


# With the C library alone, these headers of musl do not compile either: they
# include Linux kernel headers. tests/aarch64/abi/headers.py compares them.
KERNEL_HEADERS = {"sys/kd.h", "sys/soundcard.h", "sys/vt.h"}


def numeric(include, imports, names):
    """Names whose expansion is an integer or pointer constant."""
    flags = ["cc", "-std=c11", "-D_GNU_SOURCE", "-nostdinc", "-isystem", str(include), "-ffreestanding", "-fno-builtin"]

    def rejected(tried):
        code = imports + "".join(f"enum {{ sdk_probe_{i} = (int)((unsigned long long)({n}) >> 63) }};\n"
                                 for i, n in enumerate(tried))
        text = subprocess.run([*flags, "-w", "-E", "-x", "c", "-"], text=True, input=code, capture_output=True, check=True)
        # Without line markers, an error is reported at the probe itself and
        # not at the definition of the macro.
        lines = [line for line in text.stdout.splitlines() if not line.startswith("#")]
        # A probe may take several lines. Each starts one.
        starts = [n for n, line in enumerate(lines, 1) if re.match(r"enum \{ sdk_probe_\d+ =", line)]
        run = subprocess.run([*flags, "-w", "-fmax-errors=0", "-fsyntax-only", "-fpreprocessed", "-x", "c", "-"],
                             text=True, input="\n".join(lines) + "\n", capture_output=True)
        bad = {bisect.bisect(starts, int(n)) - 1 for n in re.findall(r"^<stdin>:(\d+):\d+: error:", run.stderr, re.M)}
        if len(starts) != len(tried) or bool(run.returncode) != bool(bad) or -1 in bad:
            raise ValueError("unrelated failure of the constant probe: " + run.stderr[:2000])
        return {tried[i] for i in bad}

    left, found = sorted(names), set()
    while left:
        # An undeclared name is reported once only, so repeat until no error
        # is left. A bad expansion can also hide the next good one, so the
        # rejected names get another try together.
        good, bad = left, set()
        while good and (more := rejected(good)):
            bad |= more
            good = [n for n in good if n not in more]
        found |= set(good)
        left = sorted(bad) if good else []
    return found


STRING = re.compile(r'(?:"(?:\\.|[^"\\])*"\s*)+')


def expansions(include, imports, names):
    """Fully expanded text, for the macros that are not numbers."""
    code = imports + "".join(f'"@sdk {n}@" {n}\n' for n in sorted(names)) + '"@sdk @"\n'
    text = compile_source(include, code, "-E", "-P")
    parts = re.split(r'"@sdk (\w*)@"', text)[1:]
    result = {"text " + n: " ".join(body.split()) for n, body in zip(parts[::2], parts[1::2]) if n}
    if len(result) != len(names):
        raise ValueError("malformed macro text probe")
    return result


def values(headers, required, reference, imports):
    constants = {name for definitions in required.values() for name in definitions}
    strings = set()
    for file in headers:
        for line in file.read_text().splitlines():
            m = re.match(r"^#define ([A-Z][A-Z0-9_]*|_IO[FLN]BF|_SC_\w+|__NR_\w+|SYS_\w+|_PATH_[UW]TMP)\s+(.+)", line)
            if not m or m[1] in {"SIGRTMIN","SIGRTMAX","MB_CUR_MAX","FLT_ROUNDS"} or m[1].startswith("VELC_") or m[1] == "NULL" or m[2].startswith("{"):
                continue
            if re.fullmatch(r"(?:FLT|DBL|LDBL)_(?:MIN|MAX|EPSILON|TRUE_MIN)", m[1]):
                continue  # compare the actual floating data, not an integer conversion
            (strings if m[1] in UTMP_STRINGS or STRING.fullmatch(m[2]) else constants).add(m[1])
    pinned = {name for definitions in required.values() for name in definitions}
    numbers = numeric(reference, imports, constants)
    if not pinned <= numbers:
        raise ValueError("pinned constants are not numbers: " + ", ".join(sorted(pinned - numbers)))
    texts, constants = constants - numbers, numbers
    terms = {}
    for t in sorted(set(RECORDS) | set(SCALARS)):
        terms["sizeof " + t] = f"sizeof({t})"
        terms["alignof " + t] = f"_Alignof({t})"
        terms["representation " + t] = f"KIND(*(({t} *)0))"
    for t, fields in RECORDS.items():
        for field in fields.split():
            key = f"{t}.{field}"
            terms["offset " + key] = f"offsetof({t},{field})"
            terms["extent " + key] = f"sizeof((({t} *)0)->{field})"
            terms["representation " + key] = f"KIND((({t} *)0)->{field})"
    for n in sorted(constants):
        terms["value " + n] = n
        terms["type " + n] = f"KIND({n})"
    return terms, sorted(strings), texts


KIND = """#define KIND(x) _Generic((x), char: 1, signed char: 2, unsigned char: 3, short: 4, unsigned short: 5, int: 6, unsigned int: 7, long: 8, unsigned long: 9, long long: 10, unsigned long long: 11, void *: 12, default: 0)
"""


def packed(include, imports, terms, formats, outfile):
    source = imports + KIND + """
__attribute__((used,section(".velc_layout"),aligned(8)))
const unsigned long long data[] = {
""" + "".join("    (unsigned long long)(" + t + "),\n" for t in terms.values()) + "};\n"
    source += """__attribute__((used,section(".velc_formats"),aligned(1)))
const char strings[] =
""" + "".join('    ' + f + ' "\\0"\n' for f in formats) + ";\n"
    for dtype,prefix in (("float","FLT"),("double","DBL"),("long double","LDBL")):
        floating=",".join(prefix+"_"+s for s in ("MIN","MAX","EPSILON","TRUE_MIN"))
        source+=f'__attribute__((used,section(".velc_init"))) const {dtype} limits_{prefix}[4]={{{floating}}};\n'
    source += """
struct initializers {
    struct in6_addr any, loopback;
    pthread_rwlock_t lock;
};
__attribute__((used,section(".velc_init"),aligned(1)))
const struct initializers values = { IN6ADDR_ANY_INIT, IN6ADDR_LOOPBACK_INIT, PTHREAD_RWLOCK_INITIALIZER };
"""
    compile_source(include, source, "-c", "-o", str(outfile))
    if ".rela.velc_" in subprocess.check_output(["readelf", "-Wr", outfile], text=True):
        raise ValueError("relocation in numeric ABI records")
    sections = []
    for section in ("layout", "formats", "init"):
        dest = outfile.with_suffix("." + section)
        subprocess.run(["objcopy", "-O", "binary", "-j", ".velc_" + section, outfile, dest], check=True)
        sections.append(dest.read_bytes())
    raw, texts, initializers = sections
    result = dict(zip(terms, struct.unpack("<" + "Q" * len(terms), raw), strict=True))
    result["initializers: IN6ADDR_ANY, IN6ADDR_LOOPBACK, PTHREAD_RWLOCK"] = initializers.hex()
    pieces = texts.decode("ascii").split("\0")
    if pieces[-2:] != ["", ""] or len(pieces) != len(formats) + 2:
        raise ValueError("malformed format-string probe")
    result.update(dict(zip(formats, pieces[:-2], strict=True)))
    return result


def changed(expected, candidate):
    return {k: (expected.get(k), candidate.get(k)) for k in sorted(expected.keys() | candidate.keys())
            if expected.get(k) != candidate.get(k)}


def main():
    ap = argparse.ArgumentParser()
    for key in ("include", "reference", "names", "out"):
        ap.add_argument(key, type=Path)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    headers = sorted(p for p in a.include.rglob("*.h") if "bits" not in p.parts)
    # The compiler-provided C atomics header is not in the pinned musl
    # include tree. Its sole compiler dependency, declarations and runtime
    # behavior are checked separately via tools/velc-cc in atomics.sh.
    compiler_headers = [p for p in headers if p.relative_to(a.include).as_posix() == "stdatomic.h"]
    kernel_headers = [p for p in headers if p.relative_to(a.include).as_posix() in KERNEL_HEADERS]
    if len(kernel_headers) != len(KERNEL_HEADERS):
        raise ValueError("missing header that needs the kernel headers")
    headers = [p for p in headers if p not in compiler_headers + kernel_headers]
    paths = [p.relative_to(a.include).as_posix() for p in headers]
    lines = [f"#include <{name}>\n" for name in paths]
    for line in lines:
        for cxx in (False, True):
            compile_source(a.include, line * 2, "-fsyntax-only", cxx=cxx)
    # Pinned headers such as sys/poll.h redirect with a deliberate warning.
    redirects = {name for name in paths if "#warning redirecting" in (a.reference / name).read_text()}
    if "sys/poll.h" not in redirects:
        raise ValueError("redirect headers not recognized")
    imports = "".join(f"#include <{name}>\n" for name in paths if name not in redirects)
    compile_source(a.include, imports, "-fsyntax-only", cxx=True)
    compile_source(a.include, imports, "-fsyntax-only")
    symbols = set(a.names.read_text().split())
    # The reference profile itself must not declare its strong implementation aliases.
    ref_pp = subprocess.check_output(["cc","-D_GNU_SOURCE","-nostdinc","-isystem",str(a.reference),"-E","-P","-x","c","-"],input=imports,text=True)
    for name in WIDE_ALIASES:
        if re.search(r"\b__"+name+r"\s*\(",ref_pp) or not re.search(r"\b"+name+r"\s*\(",ref_pp):
            raise ValueError("wide public/private reference declaration drift: "+name)
    # These are defined ELF aliases, not prototypes in the actual musl SDK.
    # Check both header sets before excluding exactly those two declarations.
    native_pp=subprocess.check_output(["cc","-D_GNU_SOURCE","-nostdinc","-isystem",str(a.include),"-E","-P","-x","c","-"],input=imports,text=True)
    for private, public in ELF_ONLY_PAIRS.items():
        for pp in (ref_pp,native_pp):
            if re.search(r"\b"+private+r"\s*\(",pp) or not re.search(r"\b"+public+r"\s*\(",pp):
                raise ValueError("declared/public vs ELF-only alias drift: "+private)
    for private, public in ELF_ONLY_OBJECTS.items():
        for pp in (ref_pp,native_pp):
            if re.search(r"\b"+private+r"\s*[,;]",pp) or not re.search(r"\b"+public+r"\s*[,;]",pp):
                raise ValueError("declared/public vs ELF-only object alias drift: "+private)
    for name in sorted(ELF_ONLY_FUNCTIONS):
        prototype = re.compile(r"\b"+re.escape(name)+r"\s*\(")
        for side, pp in (("musl", ref_pp), ("velc", native_pp)):
            if prototype.search(pp):
                raise ValueError(side+" unexpectedly declares ELF-only function: "+name)
    s92_sdk_scope(symbols, INTERNAL)
    for side, include in (("musl", a.reference), ("velc", a.include)):
        s92_no_declarations(include, imports, side)
    if not INTERNAL <= symbols:
        raise ValueError("review removed internal symbols")
    checked = declarations(a.include, a.reference, imports, symbols - INTERNAL)
    required = pinned_constants()
    verify_pinned_constants(a.include, a.reference, required)
    large = "#define _LARGEFILE64_SOURCE 1\n" + imports
    terms, formats, texts = values(headers, required, a.reference, large)
    expected = packed(a.reference, large, terms, formats, a.out / "reference.o")
    candidate = packed(a.include, large, terms, formats, a.out / "candidate.o")
    expected.update(expansions(a.reference, large, texts))
    candidate.update(expansions(a.include, large, texts))
    differences = changed(expected, candidate)
    if differences:
        raise ValueError(f"ABI records differ (musl, candidate): {differences}")
    if not UTMP_STRINGS <= candidate.keys():
        raise ValueError("missing utmp path literal probes")
    wrong_utmp = packed(a.include, "#define _LARGEFILE64_SOURCE 1\n" + imports +
                        "#undef UTMP_FILE\n#define UTMP_FILE _PATH_WTMP\n",
                        terms, formats, a.out / "wrong-utmp-alias.o")
    wrong_utmp.update(expansions(a.include, large, texts))
    if set(changed(candidate, wrong_utmp)) != {"UTMP_FILE"}:
        raise ValueError("utmp path literal alias control missed")
    altered = dict(candidate)
    altered["offset struct stat.st_size"] += 1
    if set(changed(expected, altered)) != {"offset struct stat.st_size"}:
        raise ValueError("layout control missed")
    result = {
        "headers": paths, "checked_declarations": checked, "not_public_declarations": sorted(INTERNAL),
        "records": candidate,
        "compiler_headers_checked_separately": [p.name for p in compiler_headers],
        "headers_that_need_kernel_headers": sorted(KERNEL_HEADERS),
        "redirect_headers_checked_alone": sorted(redirects),
        "notes": [
            "x86-64 Linux LP64, GNU features, C11 and C++17 direct header self-containment.",
            "C redeclarations, selected scalar types, sizes, alignment, offsets and constants.",
            "No proof of all feature modes, transitive includes, C++ overloads or full ABI.",
        ],
    }
    (a.out / "sdk.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(f"PASS SDK ABI: {len(paths)} self-contained C/C++ headers, "
          f"{len(checked)} native declarations, {len(candidate)} records vs musl")

if __name__ == "__main__":
    main()
