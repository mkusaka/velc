#ifndef VELC_UCHAR_H
#define VELC_UCHAR_H
#include <features.h>
#include <stddef.h>
#ifndef __VELC_MBSTATE
#define __VELC_MBSTATE
typedef struct { unsigned int __state, __reserved; } mbstate_t;
#endif
#if !defined(__cplusplus) || __cplusplus<201103L
typedef unsigned short char16_t;
typedef unsigned int char32_t;
#endif
__VELC_BEGIN
size_t c16rtomb(char *__restrict, char16_t, mbstate_t *__restrict);
size_t c32rtomb(char *__restrict, char32_t, mbstate_t *__restrict);
size_t mbrtoc16(char16_t *__restrict, const char *__restrict, size_t, mbstate_t *__restrict);
size_t mbrtoc32(char32_t *__restrict, const char *__restrict, size_t, mbstate_t *__restrict);
__VELC_END
#endif
