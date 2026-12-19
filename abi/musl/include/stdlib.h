#ifndef VELC_STDLIB_H
#define VELC_STDLIB_H
#include <features.h>
#include <stddef.h>
#define EXIT_SUCCESS 0
#define RAND_MAX 0x7fffffff
#define EXIT_FAILURE 1
typedef struct { int quot, rem; } div_t;
typedef struct { long quot, rem; } ldiv_t;
typedef struct { long long quot, rem; } lldiv_t;
#define MB_CUR_MAX (__ctype_get_mb_cur_max())
__VELC_BEGIN
size_t __ctype_get_mb_cur_max(void);
int mblen(const char *, size_t);
int mbtowc(wchar_t *__restrict, const char *__restrict, size_t);
int wctomb(char *, wchar_t);
size_t mbstowcs(wchar_t *__restrict, const char *__restrict, size_t);
size_t wcstombs(char *__restrict, const wchar_t *__restrict, size_t);
int abs(int);
int rand(void);
void srand(unsigned);
#ifdef __VELC_POSIX
int rand_r(unsigned *);
#endif
long labs(long);
long long llabs(long long);
div_t div(int, int);
ldiv_t ldiv(long, long);
lldiv_t lldiv(long long, long long);
__VELC_NORETURN void abort(void);
__VELC_NORETURN void exit(int);
__VELC_NORETURN void _Exit(int);
int system(const char *);
int atexit(void (*)(void));
int at_quick_exit(void (*)(void));
__VELC_NORETURN void quick_exit(int);
char *getenv(const char *);
double atof(const char *);
#ifdef __VELC_EXT
int getloadavg(double *, int);
#endif
int atoi(const char *);
long atol(const char *);
long long atoll(const char *);
double strtod(const char *__restrict, char **__restrict);
float strtof(const char *__restrict, char **__restrict);
long double strtold(const char *__restrict, char **__restrict);
#ifdef _GNU_SOURCE
#ifndef VELC_LOCALE_T
#define VELC_LOCALE_T
typedef struct __locale_struct *locale_t;
#endif
double strtod_l(const char *__restrict, char **__restrict, locale_t);
float strtof_l(const char *__restrict, char **__restrict, locale_t);
long double strtold_l(const char *__restrict, char **__restrict, locale_t);
#endif
long strtol(const char *__restrict, char **__restrict, int);
unsigned long strtoul(const char *__restrict, char **__restrict, int);
long long strtoll(const char *__restrict, char **__restrict, int);
unsigned long long strtoull(const char *__restrict, char **__restrict, int);
void *malloc(size_t);
void *calloc(size_t, size_t);
void *realloc(void *, size_t);
void *aligned_alloc(size_t, size_t);
void free(void *);
void qsort(void *, size_t, size_t, int (*)(const void *, const void *));
void *bsearch(const void *, const void *, size_t, size_t, int (*)(const void *, const void *));
#ifdef __VELC_POSIX
int mkstemp(char *);
char *mkdtemp(char *);
int setenv(const char *, const char *, int);
int unsetenv(const char *);
int getsubopt(char **, char *const *, char **);
int putenv(char *);
int posix_memalign(void **, size_t, size_t);
char *realpath(const char *__restrict, char *__restrict);
#endif
#ifdef __VELC_EXT
void *valloc(size_t);
void *memalign(size_t, size_t);
int mkostemps(char *, int, int);
int mkostemp(char *, int);
int mkstemps(char *, int);
void *reallocarray(void *, size_t, size_t);
#endif
#ifdef _GNU_SOURCE
char *ecvt(double, int, int *, int *);
char *fcvt(double, int, int *, int *);
char *gcvt(double, int, char *);
int clearenv(void);
char *secure_getenv(const char *);
void qsort_r(void *, size_t, size_t, int (*)(const void *, const void *, void *), void *);
#endif
#if defined(__VELC_EXT) || defined(_XOPEN_SOURCE)
int posix_openpt(int);
int grantpt(int);
int unlockpt(int);
char *ptsname(int);
#endif
#ifdef _GNU_SOURCE
int ptsname_r(int, char *, size_t);
#endif
#if defined(_XOPEN_SOURCE) || defined(__VELC_EXT)
double drand48(void);
double erand48(unsigned short [3]);
long a64l(const char *);
char *l64a(long);
long lrand48(void);
long nrand48(unsigned short [3]);
long mrand48(void);
long jrand48(unsigned short [3]);
void srand48(long);
unsigned short *seed48(unsigned short [3]);
void lcong48(unsigned short [7]);
long random(void);
void srandom(unsigned);
char *initstate(unsigned, char *, size_t);
char *setstate(char *);
#endif
__VELC_END
#endif
