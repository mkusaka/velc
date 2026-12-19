#include <sys/mman.h>
#ifdef __cplusplus
#define A(cond) static_assert(cond,"mman ABI")
#else
#define A(cond) _Static_assert(cond,"mman ABI")
#endif
A(MS_ASYNC==1 && MS_INVALIDATE==2 && MS_SYNC==4 && POSIX_MADV_DONTNEED==4 && MADV_DONTNEED==4 && MLOCK_ONFAULT==1);
int (*advise_priv)(void *,size_t,int)=madvise;
int (*advise_posix)(void *,size_t,int)=posix_madvise;
int (*map_status)(void *,size_t,unsigned char *)=mincore;
int (*map_write)(void *,size_t,int)=msync;
int (*map_lock)(const void *,size_t)=mlock;
int (*map_unlock)(const void *,size_t)=munlock;
int (*map_lock_flags)(const void *,size_t,unsigned)=mlock2;
