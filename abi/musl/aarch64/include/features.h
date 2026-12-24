#ifndef _FEATURES_H
#define _FEATURES_H
#if !defined(__aarch64__) || !defined(__linux__) || !defined(__LP64__) || defined(__AARCH64EB__)
#error "velc AArch64 headers require little-endian AArch64 Linux LP64"
#endif
#if defined(_ALL_SOURCE) && !defined(_GNU_SOURCE)
#define _GNU_SOURCE 1
#endif
#if defined(_DEFAULT_SOURCE) && !defined(_BSD_SOURCE)
#define _BSD_SOURCE 1
#endif
#if !defined(__STRICT_ANSI__) && !defined(_POSIX_SOURCE) && !defined(_POSIX_C_SOURCE) && !defined(_XOPEN_SOURCE) && !defined(_GNU_SOURCE) && !defined(_BSD_SOURCE)
#define _BSD_SOURCE 1
#define _XOPEN_SOURCE 700
#endif
#if __STDC_VERSION__ >= 199901L
#define __restrict restrict
#define __inline inline
#elif defined(__cplusplus)
#define __inline inline
#elif !defined(__GNUC__)
#define __inline
#endif
#if __STDC_VERSION__ < 199901L && !defined(__GNUC__)
#define __restrict
#endif
#if __STDC_VERSION__ < 201112L
#ifdef __GNUC__
#define _Noreturn __attribute__((__noreturn__))
#else
#define _Noreturn
#endif
#endif
#endif
/* Outside the guard: a program may request more features between includes. */
#if !defined(__VELC_POSIX) && (defined(_POSIX_SOURCE) || defined(_POSIX_C_SOURCE) || defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE))
#define __VELC_POSIX 1
#endif
