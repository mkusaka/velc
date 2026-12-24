#ifndef VELC_WCHAR_H
#define VELC_WCHAR_H
#include <features.h>
#include <stddef.h>
#include <stdint.h>
#include <stdarg.h>
#include <stdio.h>
#ifdef __VELC_POSIX
#include <locale.h>
#endif
typedef __WINT_TYPE__ wint_t;
#ifndef __VELC_MBSTATE
#define __VELC_MBSTATE
typedef struct { unsigned int __state, __reserved; } mbstate_t;
#endif
#define WEOF 0xffffffffU
__VELC_BEGIN
int swprintf(wchar_t *__restrict, size_t, const wchar_t *__restrict, ...);
int vswprintf(wchar_t *__restrict, size_t, const wchar_t *__restrict, va_list);
int fwprintf(FILE *__restrict, const wchar_t *__restrict, ...);
int vfwprintf(FILE *__restrict, const wchar_t *__restrict, va_list);
int wprintf(const wchar_t *__restrict, ...);
int vwprintf(const wchar_t *__restrict, va_list);
int fwscanf(FILE *__restrict, const wchar_t *__restrict, ...);
int vfwscanf(FILE *__restrict, const wchar_t *__restrict, va_list);
int swscanf(const wchar_t *__restrict, const wchar_t *__restrict, ...);
int vswscanf(const wchar_t *__restrict, const wchar_t *__restrict, va_list);
int wscanf(const wchar_t *__restrict, ...);
int vwscanf(const wchar_t *__restrict, va_list);
#ifdef __VELC_POSIX
FILE *open_wmemstream(wchar_t **, size_t *);
#endif
int fwide(FILE *, int);
wint_t fgetwc(FILE *);
wint_t getwc(FILE *);
wint_t getwchar(void);
wint_t fputwc(wchar_t, FILE *);
wint_t putwc(wchar_t, FILE *);
wint_t putwchar(wchar_t);
wint_t ungetwc(wint_t, FILE *);
wchar_t *fgetws(wchar_t *__restrict, int, FILE *__restrict);
int fputws(const wchar_t *__restrict, FILE *__restrict);
#ifdef _GNU_SOURCE
wint_t fgetwc_unlocked(FILE *);
wint_t getwc_unlocked(FILE *);
wint_t getwchar_unlocked(void);
wint_t fputwc_unlocked(wchar_t, FILE *);
wint_t putwc_unlocked(wchar_t, FILE *);
wint_t putwchar_unlocked(wchar_t);
wchar_t *fgetws_unlocked(wchar_t *__restrict, int, FILE *__restrict);
int fputws_unlocked(const wchar_t *__restrict, FILE *__restrict);
#endif
#if defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
int wcwidth(wchar_t);
int wcswidth(const wchar_t *,size_t);
#endif
struct tm;
size_t wcsftime(wchar_t *__restrict,size_t,const wchar_t *__restrict,const struct tm *__restrict);
#ifdef __VELC_POSIX
size_t wcsftime_l(wchar_t *__restrict,size_t,const wchar_t *__restrict,const struct tm *__restrict,locale_t);
#endif
wint_t btowc(int);
int wctob(wint_t);
size_t wcslen(const wchar_t *);
float wcstof(const wchar_t *__restrict, wchar_t **__restrict);
double wcstod(const wchar_t *__restrict, wchar_t **__restrict);
long double wcstold(const wchar_t *__restrict, wchar_t **__restrict);
long wcstol(const wchar_t *__restrict, wchar_t **__restrict, int);
long long wcstoll(const wchar_t *__restrict, wchar_t **__restrict, int);
unsigned long wcstoul(const wchar_t *__restrict, wchar_t **__restrict, int);
unsigned long long wcstoull(const wchar_t *__restrict, wchar_t **__restrict, int);
int wcscmp(const wchar_t *, const wchar_t *);
int wcscoll(const wchar_t *, const wchar_t *);
size_t wcsxfrm(wchar_t *__restrict,const wchar_t *__restrict,size_t);
#ifdef __VELC_POSIX
int wcscoll_l(const wchar_t *,const wchar_t *,locale_t);
size_t wcsxfrm_l(wchar_t *__restrict,const wchar_t *__restrict,size_t,locale_t);
int wcscasecmp(const wchar_t *,const wchar_t *);
int wcsncasecmp(const wchar_t *,const wchar_t *,size_t);
int wcscasecmp_l(const wchar_t *,const wchar_t *,locale_t);
int wcsncasecmp_l(const wchar_t *,const wchar_t *,size_t,locale_t);
wchar_t *wcsdup(const wchar_t *);
#endif
int wcsncmp(const wchar_t *, const wchar_t *, size_t);
wchar_t *wcscat(wchar_t *__restrict,const wchar_t *__restrict);
wchar_t *wcsncat(wchar_t *__restrict,const wchar_t *__restrict,size_t);
size_t wcsspn(const wchar_t *,const wchar_t *);
size_t wcscspn(const wchar_t *,const wchar_t *);
wchar_t *wcspbrk(const wchar_t *,const wchar_t *);
wchar_t *wcstok(wchar_t *__restrict,const wchar_t *__restrict,wchar_t **__restrict);
wchar_t *wcschr(const wchar_t *, wchar_t);
wchar_t *wcsrchr(const wchar_t *, wchar_t);
wchar_t *wcscpy(wchar_t *__restrict, const wchar_t *__restrict);
wchar_t *wcsncpy(wchar_t *__restrict, const wchar_t *__restrict, size_t);
wchar_t *wcsstr(const wchar_t *__restrict, const wchar_t *__restrict);
wchar_t *wcswcs(const wchar_t *, const wchar_t *);
#ifdef __VELC_POSIX
size_t wcsnlen(const wchar_t *, size_t);
wchar_t *wcpcpy(wchar_t *__restrict, const wchar_t *__restrict);
wchar_t *wcpncpy(wchar_t *__restrict, const wchar_t *__restrict, size_t);
#endif
wchar_t *wmemchr(const wchar_t *, wchar_t, size_t);
int wmemcmp(const wchar_t *, const wchar_t *, size_t);
wchar_t *wmemcpy(wchar_t *__restrict, const wchar_t *__restrict, size_t);
wchar_t *wmemmove(wchar_t *, const wchar_t *, size_t);
wchar_t *wmemset(wchar_t *, wchar_t, size_t);
int mbsinit(const mbstate_t *);
size_t mbrtowc(wchar_t *__restrict, const char *__restrict, size_t, mbstate_t *__restrict);
size_t wcrtomb(char *__restrict, wchar_t, mbstate_t *__restrict);
size_t mbrlen(const char *__restrict, size_t, mbstate_t *__restrict);
size_t mbsrtowcs(wchar_t *__restrict, const char **__restrict, size_t, mbstate_t *__restrict);
size_t wcsrtombs(char *__restrict, const wchar_t **__restrict, size_t, mbstate_t *__restrict);
#ifdef __VELC_POSIX
size_t mbsnrtowcs(wchar_t *__restrict, const char **__restrict, size_t, size_t, mbstate_t *__restrict);
size_t wcsnrtombs(char *__restrict, const wchar_t **__restrict, size_t, size_t, mbstate_t *__restrict);
#endif
__VELC_END
#endif
