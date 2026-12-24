#ifndef VELC_FEATURES_H
#define VELC_FEATURES_H
#if !defined(__aarch64__) || !defined(__linux__) || !defined(__LP64__) || defined(__AARCH64EB__)
#error "velc AArch64 headers require little-endian AArch64 Linux LP64"
#endif
#if defined(_DEFAULT_SOURCE) && !defined(_BSD_SOURCE)
#define _BSD_SOURCE 1
#endif
#if defined(_ALL_SOURCE) && !defined(_GNU_SOURCE)
#define _GNU_SOURCE 1
#endif
#if !defined(__STRICT_ANSI__) && !defined(_POSIX_SOURCE) && !defined(_POSIX_C_SOURCE) && !defined(_XOPEN_SOURCE) && !defined(_GNU_SOURCE) && !defined(_BSD_SOURCE)
#define _BSD_SOURCE 1
#define _XOPEN_SOURCE 700
#endif
#if defined(_POSIX_SOURCE) || defined(_POSIX_C_SOURCE) || defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
#define __VELC_POSIX 1
#endif
#if defined(_BSD_SOURCE) || defined(_GNU_SOURCE)
#define __VELC_EXT 1
#endif
#if !(defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L) && defined(__GNUC__)
#define _Noreturn __attribute__((__noreturn__))
#endif
#ifdef __cplusplus
#define __VELC_BEGIN extern "C" {
#define __VELC_END }
#else
#define __VELC_BEGIN
#define __VELC_END
#endif
#if defined(__GNUC__) || defined(__clang__)
#define __VELC_NORETURN __attribute__((__noreturn__))
#else
#define __VELC_NORETURN
#endif
#endif
