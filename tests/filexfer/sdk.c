#include <fcntl.h>
#include <unistd.h>
#include <sys/sendfile.h>
#ifdef __cplusplus
#define A(cond) static_assert(cond,"file range ABI")
#else
#define A(cond) _Static_assert(cond,"file range ABI")
#endif
A(sizeof(off_t)==8 && sizeof(off64_t)==8 && sizeof(ssize_t)==8);
A(POSIX_FADV_NORMAL==0 && POSIX_FADV_NOREUSE==5 && FALLOC_FL_KEEP_SIZE==1 && FALLOC_FL_PUNCH_HOLE==2);
A(SYNC_FILE_RANGE_WAIT_BEFORE==1 && SYNC_FILE_RANGE_WRITE==2 && SYNC_FILE_RANGE_WAIT_AFTER==4);
ssize_t (*linux_copy)(int,off_t *,int,off_t *,size_t,unsigned)=copy_file_range;
ssize_t (*linux_send)(int,int,off64_t *,size_t)=sendfile64;
int (*linux_advise)(int,off64_t,off64_t,int)=posix_fadvise64;
int (*linux_posix_alloc)(int,off64_t,off64_t)=posix_fallocate64;
int (*linux_falloc)(int,int,off64_t,off64_t)=fallocate64;
ssize_t (*linux_ahead)(int,off_t,size_t)=readahead;
int (*linux_range)(int,off_t,off_t,unsigned)=sync_file_range;
