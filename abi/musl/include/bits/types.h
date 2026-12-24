/* Types and byte order shared by the public headers, for little-endian LP64
 * Linux on x86-64 and AArch64. A header defines __VELC_NEED_<name> for each
 * type that it must expose, then includes this file, which has no include
 * guard. Nothing else becomes visible. */
#define __LITTLE_ENDIAN 1234
#define __BIG_ENDIAN 4321
#define __BYTE_ORDER 1234
#define __USE_TIME_BITS64 1
#define __LONG_MAX 0x7fffffffffffffffL

/* Integer and pointer types that are the same on both architectures. */
#if defined(__VELC_NEED_size_t) && !defined(__VELC_HAVE_size_t)
typedef unsigned long size_t;
#define __VELC_HAVE_size_t
#endif
#undef __VELC_NEED_size_t
#if defined(__VELC_NEED_ptrdiff_t) && !defined(__VELC_HAVE_ptrdiff_t)
typedef long ptrdiff_t;
#define __VELC_HAVE_ptrdiff_t
#endif
#undef __VELC_NEED_ptrdiff_t
#if defined(__VELC_NEED_ssize_t) && !defined(__VELC_HAVE_ssize_t)
typedef long ssize_t;
#define __VELC_HAVE_ssize_t
#endif
#undef __VELC_NEED_ssize_t
#if defined(__VELC_NEED_intptr_t) && !defined(__VELC_HAVE_intptr_t)
typedef long intptr_t;
#define __VELC_HAVE_intptr_t
#endif
#undef __VELC_NEED_intptr_t
#if defined(__VELC_NEED_uintptr_t) && !defined(__VELC_HAVE_uintptr_t)
typedef unsigned long uintptr_t;
#define __VELC_HAVE_uintptr_t
#endif
#undef __VELC_NEED_uintptr_t
#if defined(__VELC_NEED_regoff_t) && !defined(__VELC_HAVE_regoff_t)
typedef long regoff_t;
#define __VELC_HAVE_regoff_t
#endif
#undef __VELC_NEED_regoff_t
#if defined(__VELC_NEED_register_t) && !defined(__VELC_HAVE_register_t)
typedef long register_t;
#define __VELC_HAVE_register_t
#endif
#undef __VELC_NEED_register_t
#if defined(__VELC_NEED_time_t) && !defined(__VELC_HAVE_time_t)
typedef long time_t;
#define __VELC_HAVE_time_t
#endif
#undef __VELC_NEED_time_t
#if defined(__VELC_NEED_suseconds_t) && !defined(__VELC_HAVE_suseconds_t)
typedef long suseconds_t;
#define __VELC_HAVE_suseconds_t
#endif
#undef __VELC_NEED_suseconds_t
#if defined(__VELC_NEED_clock_t) && !defined(__VELC_HAVE_clock_t)
typedef long clock_t;
#define __VELC_HAVE_clock_t
#endif
#undef __VELC_NEED_clock_t
#if defined(__VELC_NEED_int8_t) && !defined(__VELC_HAVE_int8_t)
typedef signed char int8_t;
#define __VELC_HAVE_int8_t
#endif
#undef __VELC_NEED_int8_t
#if defined(__VELC_NEED_int16_t) && !defined(__VELC_HAVE_int16_t)
typedef signed short int16_t;
#define __VELC_HAVE_int16_t
#endif
#undef __VELC_NEED_int16_t
#if defined(__VELC_NEED_int32_t) && !defined(__VELC_HAVE_int32_t)
typedef signed int int32_t;
#define __VELC_HAVE_int32_t
#endif
#undef __VELC_NEED_int32_t
#if defined(__VELC_NEED_int64_t) && !defined(__VELC_HAVE_int64_t)
typedef signed long int64_t;
#define __VELC_HAVE_int64_t
#endif
#undef __VELC_NEED_int64_t
#if defined(__VELC_NEED_intmax_t) && !defined(__VELC_HAVE_intmax_t)
typedef signed long intmax_t;
#define __VELC_HAVE_intmax_t
#endif
#undef __VELC_NEED_intmax_t
#if defined(__VELC_NEED_uint8_t) && !defined(__VELC_HAVE_uint8_t)
typedef unsigned char uint8_t;
#define __VELC_HAVE_uint8_t
#endif
#undef __VELC_NEED_uint8_t
#if defined(__VELC_NEED_uint16_t) && !defined(__VELC_HAVE_uint16_t)
typedef unsigned short uint16_t;
#define __VELC_HAVE_uint16_t
#endif
#undef __VELC_NEED_uint16_t
#if defined(__VELC_NEED_uint32_t) && !defined(__VELC_HAVE_uint32_t)
typedef unsigned int uint32_t;
#define __VELC_HAVE_uint32_t
#endif
#undef __VELC_NEED_uint32_t
#if defined(__VELC_NEED_uint64_t) && !defined(__VELC_HAVE_uint64_t)
typedef unsigned long uint64_t;
#define __VELC_HAVE_uint64_t
#endif
#undef __VELC_NEED_uint64_t
#if defined(__VELC_NEED_u_int64_t) && !defined(__VELC_HAVE_u_int64_t)
typedef unsigned long u_int64_t;
#define __VELC_HAVE_u_int64_t
#endif
#undef __VELC_NEED_u_int64_t
#if defined(__VELC_NEED_uintmax_t) && !defined(__VELC_HAVE_uintmax_t)
typedef unsigned long uintmax_t;
#define __VELC_HAVE_uintmax_t
#endif
#undef __VELC_NEED_uintmax_t
#if defined(__VELC_NEED_wint_t) && !defined(__VELC_HAVE_wint_t)
typedef unsigned wint_t;
#define __VELC_HAVE_wint_t
#endif
#undef __VELC_NEED_wint_t
#if defined(__VELC_NEED_wctype_t) && !defined(__VELC_HAVE_wctype_t)
typedef unsigned long wctype_t;
#define __VELC_HAVE_wctype_t
#endif
#undef __VELC_NEED_wctype_t
#if defined(__VELC_NEED_mode_t) && !defined(__VELC_HAVE_mode_t)
typedef unsigned mode_t;
#define __VELC_HAVE_mode_t
#endif
#undef __VELC_NEED_mode_t
#if defined(__VELC_NEED_off_t) && !defined(__VELC_HAVE_off_t)
typedef long off_t;
#define __VELC_HAVE_off_t
#endif
#undef __VELC_NEED_off_t
#if defined(__VELC_NEED_ino_t) && !defined(__VELC_HAVE_ino_t)
typedef unsigned long ino_t;
#define __VELC_HAVE_ino_t
#endif
#undef __VELC_NEED_ino_t
#if defined(__VELC_NEED_dev_t) && !defined(__VELC_HAVE_dev_t)
typedef unsigned long dev_t;
#define __VELC_HAVE_dev_t
#endif
#undef __VELC_NEED_dev_t
#if defined(__VELC_NEED_blkcnt_t) && !defined(__VELC_HAVE_blkcnt_t)
typedef long blkcnt_t;
#define __VELC_HAVE_blkcnt_t
#endif
#undef __VELC_NEED_blkcnt_t
#if defined(__VELC_NEED_fsblkcnt_t) && !defined(__VELC_HAVE_fsblkcnt_t)
typedef unsigned long fsblkcnt_t;
#define __VELC_HAVE_fsblkcnt_t
#endif
#undef __VELC_NEED_fsblkcnt_t
#if defined(__VELC_NEED_fsfilcnt_t) && !defined(__VELC_HAVE_fsfilcnt_t)
typedef unsigned long fsfilcnt_t;
#define __VELC_HAVE_fsfilcnt_t
#endif
#undef __VELC_NEED_fsfilcnt_t
#if defined(__VELC_NEED_pid_t) && !defined(__VELC_HAVE_pid_t)
typedef int pid_t;
#define __VELC_HAVE_pid_t
#endif
#undef __VELC_NEED_pid_t
#if defined(__VELC_NEED_id_t) && !defined(__VELC_HAVE_id_t)
typedef unsigned id_t;
#define __VELC_HAVE_id_t
#endif
#undef __VELC_NEED_id_t
#if defined(__VELC_NEED_uid_t) && !defined(__VELC_HAVE_uid_t)
typedef unsigned uid_t;
#define __VELC_HAVE_uid_t
#endif
#undef __VELC_NEED_uid_t
#if defined(__VELC_NEED_gid_t) && !defined(__VELC_HAVE_gid_t)
typedef unsigned gid_t;
#define __VELC_HAVE_gid_t
#endif
#undef __VELC_NEED_gid_t
#if defined(__VELC_NEED_key_t) && !defined(__VELC_HAVE_key_t)
typedef int key_t;
#define __VELC_HAVE_key_t
#endif
#undef __VELC_NEED_key_t
#if defined(__VELC_NEED_useconds_t) && !defined(__VELC_HAVE_useconds_t)
typedef unsigned useconds_t;
#define __VELC_HAVE_useconds_t
#endif
#undef __VELC_NEED_useconds_t
#if defined(__VELC_NEED_socklen_t) && !defined(__VELC_HAVE_socklen_t)
typedef unsigned socklen_t;
#define __VELC_HAVE_socklen_t
#endif
#undef __VELC_NEED_socklen_t
#if defined(__VELC_NEED_sa_family_t) && !defined(__VELC_HAVE_sa_family_t)
typedef unsigned short sa_family_t;
#define __VELC_HAVE_sa_family_t
#endif
#undef __VELC_NEED_sa_family_t
#if defined(__VELC_NEED_clockid_t) && !defined(__VELC_HAVE_clockid_t)
typedef int clockid_t;
#define __VELC_HAVE_clockid_t
#endif
#undef __VELC_NEED_clockid_t
#if defined(__VELC_NEED_timer_t) && !defined(__VELC_HAVE_timer_t)
typedef void *timer_t;
#define __VELC_HAVE_timer_t
#endif
#undef __VELC_NEED_timer_t
#if defined(__VELC_NEED_pthread_once_t) && !defined(__VELC_HAVE_pthread_once_t)
typedef int pthread_once_t;
#define __VELC_HAVE_pthread_once_t
#endif
#undef __VELC_NEED_pthread_once_t
#if defined(__VELC_NEED_pthread_key_t) && !defined(__VELC_HAVE_pthread_key_t)
typedef unsigned pthread_key_t;
#define __VELC_HAVE_pthread_key_t
#endif
#undef __VELC_NEED_pthread_key_t
#if defined(__VELC_NEED_pthread_spinlock_t) && !defined(__VELC_HAVE_pthread_spinlock_t)
typedef int pthread_spinlock_t;
#define __VELC_HAVE_pthread_spinlock_t
#endif
#undef __VELC_NEED_pthread_spinlock_t
#if defined(__VELC_NEED_va_list) && !defined(__VELC_HAVE_va_list)
typedef __builtin_va_list va_list;
#define __VELC_HAVE_va_list
#endif
#undef __VELC_NEED_va_list
#if defined(__VELC_NEED___isoc_va_list) && !defined(__VELC_HAVE___isoc_va_list)
typedef __builtin_va_list __isoc_va_list;
#define __VELC_HAVE___isoc_va_list
#endif
#undef __VELC_NEED___isoc_va_list
#if defined(__VELC_NEED_locale_t) && !defined(__VELC_HAVE_locale_t)
typedef struct __locale_struct *locale_t;
#define __VELC_HAVE_locale_t
#endif
#undef __VELC_NEED_locale_t

/* Architecture-specific types. */
#ifdef __aarch64__
#if defined(__VELC_NEED_nlink_t) && !defined(__VELC_HAVE_nlink_t)
typedef unsigned nlink_t;
#define __VELC_HAVE_nlink_t
#endif
#undef __VELC_NEED_nlink_t
#if defined(__VELC_NEED_blksize_t) && !defined(__VELC_HAVE_blksize_t)
typedef int blksize_t;
#define __VELC_HAVE_blksize_t
#endif
#undef __VELC_NEED_blksize_t
#if defined(__VELC_NEED_wchar_t) && !defined(__VELC_HAVE_wchar_t) && !defined(__cplusplus)
typedef unsigned wchar_t;
#define __VELC_HAVE_wchar_t
#endif
#undef __VELC_NEED_wchar_t
#else
#if defined(__VELC_NEED_nlink_t) && !defined(__VELC_HAVE_nlink_t)
typedef unsigned long nlink_t;
#define __VELC_HAVE_nlink_t
#endif
#undef __VELC_NEED_nlink_t
#if defined(__VELC_NEED_blksize_t) && !defined(__VELC_HAVE_blksize_t)
typedef long blksize_t;
#define __VELC_HAVE_blksize_t
#endif
#undef __VELC_NEED_blksize_t
#if defined(__VELC_NEED_wchar_t) && !defined(__VELC_HAVE_wchar_t) && !defined(__cplusplus)
typedef int wchar_t;
#define __VELC_HAVE_wchar_t
#endif
#undef __VELC_NEED_wchar_t
#endif
#if defined(__x86_64__) && defined(__FLT_EVAL_METHOD__) && __FLT_EVAL_METHOD__ == 2
#if defined(__VELC_NEED_float_t) && !defined(__VELC_HAVE_float_t)
typedef long double float_t;
#define __VELC_HAVE_float_t
#endif
#undef __VELC_NEED_float_t
#if defined(__VELC_NEED_double_t) && !defined(__VELC_HAVE_double_t)
typedef long double double_t;
#define __VELC_HAVE_double_t
#endif
#undef __VELC_NEED_double_t
#else
#if defined(__VELC_NEED_float_t) && !defined(__VELC_HAVE_float_t)
typedef float float_t;
#define __VELC_HAVE_float_t
#endif
#undef __VELC_NEED_float_t
#if defined(__VELC_NEED_double_t) && !defined(__VELC_HAVE_double_t)
typedef double double_t;
#define __VELC_HAVE_double_t
#endif
#undef __VELC_NEED_double_t
#endif
#if defined(__VELC_NEED_max_align_t) && !defined(__VELC_HAVE_max_align_t)
typedef struct {
    long long __ll;
    long double __ld;
} max_align_t;
#define __VELC_HAVE_max_align_t
#endif
#undef __VELC_NEED_max_align_t

/* Records. */
#if defined(__VELC_NEED_struct_timeval) && !defined(__VELC_HAVE_struct_timeval)
struct timeval {
    time_t tv_sec;
    suseconds_t tv_usec;
};
#define __VELC_HAVE_struct_timeval
#endif
#undef __VELC_NEED_struct_timeval
#if defined(__VELC_NEED_struct_timespec) && !defined(__VELC_HAVE_struct_timespec)
struct timespec {
    time_t tv_sec;
    long tv_nsec;
};
#define __VELC_HAVE_struct_timespec
#endif
#undef __VELC_NEED_struct_timespec
#if defined(__VELC_NEED_struct_iovec) && !defined(__VELC_HAVE_struct_iovec)
struct iovec {
    void *iov_base;
    size_t iov_len;
};
#define __VELC_HAVE_struct_iovec
#endif
#undef __VELC_NEED_struct_iovec
#if defined(__VELC_NEED_struct_winsize) && !defined(__VELC_HAVE_struct_winsize)
struct winsize {
    unsigned short ws_row, ws_col, ws_xpixel, ws_ypixel;
};
#define __VELC_HAVE_struct_winsize
#endif
#undef __VELC_NEED_struct_winsize
#if defined(__VELC_NEED_struct__IO_FILE) && !defined(__VELC_HAVE_struct__IO_FILE)
struct _IO_FILE {
    char __x;
};
#define __VELC_HAVE_struct__IO_FILE
#endif
#undef __VELC_NEED_struct__IO_FILE
#if defined(__VELC_NEED_FILE) && !defined(__VELC_HAVE_FILE)
typedef struct _IO_FILE FILE;
#define __VELC_HAVE_FILE
#endif
#undef __VELC_NEED_FILE
#if defined(__VELC_NEED_mbstate_t) && !defined(__VELC_HAVE_mbstate_t)
typedef struct __mbstate_t {
    unsigned __opaque1, __opaque2;
} mbstate_t;
#define __VELC_HAVE_mbstate_t
#endif
#undef __VELC_NEED_mbstate_t
#if defined(__VELC_NEED_sigset_t) && !defined(__VELC_HAVE_sigset_t)
typedef struct __sigset_t {
    unsigned long __bits[16];
} sigset_t;
#define __VELC_HAVE_sigset_t
#endif
#undef __VELC_NEED_sigset_t

/* Threads. The storage matches the ABI; the members are private. */
#ifdef __cplusplus
#if defined(__VELC_NEED_pthread_t) && !defined(__VELC_HAVE_pthread_t)
typedef unsigned long pthread_t;
#define __VELC_HAVE_pthread_t
#endif
#undef __VELC_NEED_pthread_t
#else
#if defined(__VELC_NEED_pthread_t) && !defined(__VELC_HAVE_pthread_t)
typedef struct __pthread *pthread_t;
#define __VELC_HAVE_pthread_t
#endif
#undef __VELC_NEED_pthread_t
#endif
#if defined(__VELC_NEED_pthread_mutexattr_t) && !defined(__VELC_HAVE_pthread_mutexattr_t)
typedef struct {
    unsigned __attr;
} pthread_mutexattr_t;
#define __VELC_HAVE_pthread_mutexattr_t
#endif
#undef __VELC_NEED_pthread_mutexattr_t
#if defined(__VELC_NEED_pthread_condattr_t) && !defined(__VELC_HAVE_pthread_condattr_t)
typedef struct {
    unsigned __attr;
} pthread_condattr_t;
#define __VELC_HAVE_pthread_condattr_t
#endif
#undef __VELC_NEED_pthread_condattr_t
#if defined(__VELC_NEED_pthread_barrierattr_t) && !defined(__VELC_HAVE_pthread_barrierattr_t)
typedef struct {
    unsigned __attr;
} pthread_barrierattr_t;
#define __VELC_HAVE_pthread_barrierattr_t
#endif
#undef __VELC_NEED_pthread_barrierattr_t
#if defined(__VELC_NEED_pthread_rwlockattr_t) && !defined(__VELC_HAVE_pthread_rwlockattr_t)
typedef struct {
    unsigned __attr[2];
} pthread_rwlockattr_t;
#define __VELC_HAVE_pthread_rwlockattr_t
#endif
#undef __VELC_NEED_pthread_rwlockattr_t
#if defined(__VELC_NEED_pthread_attr_t) && !defined(__VELC_HAVE_pthread_attr_t)
typedef struct {
    union {
        int __i[14];
        volatile int __vi[14];
        unsigned long __s[7];
    } __u;
} pthread_attr_t;
#define __VELC_HAVE_pthread_attr_t
#endif
#undef __VELC_NEED_pthread_attr_t
#if defined(__VELC_NEED_pthread_mutex_t) && !defined(__VELC_HAVE_pthread_mutex_t)
typedef struct {
    union {
        int __i[10];
        volatile int __vi[10];
        volatile void *volatile __p[5];
    } __u;
} pthread_mutex_t;
#define __VELC_HAVE_pthread_mutex_t
#endif
#undef __VELC_NEED_pthread_mutex_t
#if defined(__VELC_NEED_mtx_t) && !defined(__VELC_HAVE_mtx_t)
typedef struct {
    union {
        int __i[10];
        volatile int __vi[10];
        volatile void *volatile __p[5];
    } __u;
} mtx_t;
#define __VELC_HAVE_mtx_t
#endif
#undef __VELC_NEED_mtx_t
#if defined(__VELC_NEED_pthread_cond_t) && !defined(__VELC_HAVE_pthread_cond_t)
typedef struct {
    union {
        int __i[12];
        volatile int __vi[12];
        void *__p[6];
    } __u;
} pthread_cond_t;
#define __VELC_HAVE_pthread_cond_t
#endif
#undef __VELC_NEED_pthread_cond_t
#if defined(__VELC_NEED_cnd_t) && !defined(__VELC_HAVE_cnd_t)
typedef struct {
    union {
        int __i[12];
        volatile int __vi[12];
        void *__p[6];
    } __u;
} cnd_t;
#define __VELC_HAVE_cnd_t
#endif
#undef __VELC_NEED_cnd_t
#if defined(__VELC_NEED_pthread_rwlock_t) && !defined(__VELC_HAVE_pthread_rwlock_t)
typedef struct {
    union {
        int __i[14];
        volatile int __vi[14];
        void *__p[7];
    } __u;
} pthread_rwlock_t;
#define __VELC_HAVE_pthread_rwlock_t
#endif
#undef __VELC_NEED_pthread_rwlock_t
#if defined(__VELC_NEED_pthread_barrier_t) && !defined(__VELC_HAVE_pthread_barrier_t)
typedef struct {
    union {
        int __i[8];
        volatile int __vi[8];
        void *__p[4];
    } __u;
} pthread_barrier_t;
#define __VELC_HAVE_pthread_barrier_t
#endif
#undef __VELC_NEED_pthread_barrier_t
