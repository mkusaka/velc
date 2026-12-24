#ifndef VELC_UCONTEXT_H
#define VELC_UCONTEXT_H
#include <features.h>
#include <signal.h>
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
#define NGREG (sizeof(gregset_t)/sizeof(greg_t))
#endif
/* As in musl v1.2.6, these are declared but libc.a does not define them. */
struct __ucontext;
__VELC_BEGIN
int getcontext(struct __ucontext *);
void makecontext(struct __ucontext *, void (*)(), int, ...);
int setcontext(const struct __ucontext *);
int swapcontext(struct __ucontext *, const struct __ucontext *);
__VELC_END
#endif
