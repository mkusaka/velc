#ifndef VELC_STDATOMIC_H
#define VELC_STDATOMIC_H

/* No C atomic compatibility names before C++23. This C SDK does not
 * supply the C++23 <atomic> standard library implementation. */
#if defined(__cplusplus)
# if __cplusplus > 202002L
#  error "velc C SDK: C++23 stdatomic.h requires a separate C++ standard library"
# endif
#elif defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
# if defined(__VELC_COMPILER_STDATOMIC_H)
#  include __VELC_COMPILER_STDATOMIC_H
/* Keep queries usable without an out-of-line libatomic probe. The native
 * SDK promises only properly aligned, compiler lock-free widths up to 8. */
#  undef atomic_is_lock_free
#  define atomic_is_lock_free(obj) \
    ((void)(obj), sizeof(*(obj)) <= 8 && __atomic_always_lock_free(sizeof(*(obj)), 0))
# else
#  error "velc C SDK: select a C11 compiler with a private stdatomic.h using velc-cc"
# endif
#endif
#endif
