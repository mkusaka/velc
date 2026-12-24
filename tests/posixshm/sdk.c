#include <sys/mman.h>
int (*open_shm)(const char *,int,mode_t)=shm_open;
int (*unlink_shm)(const char *)=shm_unlink;
