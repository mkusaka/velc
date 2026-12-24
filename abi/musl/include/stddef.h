#ifndef VELC_STDDEF_H
#define VELC_STDDEF_H
#include <features.h>
typedef __SIZE_TYPE__ size_t;
typedef __PTRDIFF_TYPE__ ptrdiff_t;
#ifndef __cplusplus
typedef __WCHAR_TYPE__ wchar_t;
#define NULL ((void *)0)
#elif __cplusplus >= 201103L
#define NULL nullptr
#else
#define NULL 0L
#endif
#if (defined(__cplusplus) && __cplusplus >= 201103L) || (defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L)
typedef struct { long long __integer; long double __floating; } max_align_t;
#endif
#define offsetof(type, member) __builtin_offsetof(type, member)
#endif
