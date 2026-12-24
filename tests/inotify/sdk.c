#include <sys/inotify.h>
#include <stddef.h>
#ifdef __cplusplus
#define A(cond) static_assert(cond,"inotify ABI")
#else
#define A(cond) _Static_assert(cond,"inotify ABI")
#endif
A(sizeof(struct inotify_event)==16 && offsetof(struct inotify_event,mask)==4 &&
 offsetof(struct inotify_event,cookie)==8 && offsetof(struct inotify_event,len)==12 &&
 offsetof(struct inotify_event,name)==16);
A(IN_MASK_ADD==0x20000000 && IN_MASK_CREATE==0x10000000 && IN_NONBLOCK==O_NONBLOCK &&
 IN_CLOEXEC==O_CLOEXEC && IN_ONESHOT==0x80000000 && IN_ALL_EVENTS==0xfff &&
 IN_MOVE==(IN_MOVED_FROM|IN_MOVED_TO) && IN_CLOSE==(IN_CLOSE_WRITE|IN_CLOSE_NOWRITE));
int (*watch_init)(void)=inotify_init;
int (*watch_init_flags)(int)=inotify_init1;
int (*watch_add)(int,const char *,uint32_t)=inotify_add_watch;
int (*watch_remove)(int,int)=inotify_rm_watch;
