/* The calls that velc's existing units still have to make into the gap units.
   run.py --hooks links this with --wrap for each function, to test the gap
   units before those units change. */
#include <stddef.h>
extern int __velc_aio_close(int) __attribute__((visibility("hidden")));
extern int __velc_setxid(size_t, size_t, size_t, size_t) __attribute__((visibility("hidden")));
int __real_close(int);
int __wrap_close(int fd) { return __real_close(__velc_aio_close(fd)); }
/* Logical operation numbers are the x86_64 ones. */
int __wrap_setuid(unsigned id) { return __velc_setxid(105, id, 0, 0); }
int __wrap_setgid(unsigned id) { return __velc_setxid(106, id, 0, 0); }
int __wrap_setgroups(size_t n, const unsigned *list) { return __velc_setxid(116, n, (size_t)list, 0); }
