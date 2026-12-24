#ifndef VELC_STRINGS_H
#define VELC_STRINGS_H
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
#ifndef VELC_LOCALE_T
#define VELC_LOCALE_T
typedef struct __locale_struct *locale_t;
#endif
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE) || defined(_POSIX_SOURCE) || (defined(_POSIX_C_SOURCE) && _POSIX_C_SOURCE+0 < 200809L) || (defined(_XOPEN_SOURCE) && _XOPEN_SOURCE+0 < 700)
char *index(const char *, int);
char *rindex(const char *, int);
int bcmp(const void *, const void *, size_t);
void bcopy(const void *, void *, size_t);
void bzero(void *, size_t);
#endif
int ffs(int);
#ifdef __VELC_EXT
int ffsl(long);
int ffsll(long long);
#endif
int strcasecmp(const char *, const char *);
int strncasecmp(const char *, const char *, size_t);
int strcasecmp_l(const char *, const char *, locale_t);
int strncasecmp_l(const char *, const char *, size_t, locale_t);
#ifdef __cplusplus
}
#endif
#endif
