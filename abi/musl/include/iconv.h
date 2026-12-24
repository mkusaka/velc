#ifndef VELC_ICONV_H
#define VELC_ICONV_H
#include <features.h>
#include <stddef.h>
typedef void *iconv_t;
__VELC_BEGIN
iconv_t iconv_open(const char *, const char *);
size_t iconv(iconv_t, char **__restrict, size_t *__restrict, char **__restrict, size_t *__restrict);
int iconv_close(iconv_t);
__VELC_END
#endif
