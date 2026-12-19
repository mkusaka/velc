/* assert depends on NDEBUG at each inclusion. */
#ifndef VELC_ASSERT_H
#define VELC_ASSERT_H
#include <features.h>
__VELC_BEGIN
__VELC_NORETURN void __assert_fail(const char *, const char *, int, const char *);
__VELC_END
#if !defined(__cplusplus) && defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L && __STDC_VERSION__ < 202311L
#define static_assert _Static_assert
#endif
#endif
#undef assert
#ifdef NDEBUG
#define assert(e) ((void)0)
#else
#define assert(e) ((e) ? (void)0 : __assert_fail(#e, __FILE__, __LINE__, __func__))
#endif
