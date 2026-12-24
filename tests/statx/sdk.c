#include <sys/stat.h>
#include <fcntl.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(struct statx),__alignof__(struct statx),
sizeof(struct statx_timestamp),offsetof(struct statx_timestamp,tv_nsec),offsetof(struct statx,stx_ino),
offsetof(struct statx,stx_mtime),offsetof(struct statx,stx_rdev_major),offsetof(struct statx,stx_mnt_id),
offsetof(struct statx,stx_subvol),offsetof(struct statx,stx_atomic_write_segments_max),
STATX_TYPE,STATX_MODE,STATX_BASIC_STATS,STATX_BTIME,STATX_MNT_ID,STATX_DIOALIGN,
STATX_MNT_ID_UNIQUE,STATX_SUBVOL,STATX_WRITE_ATOMIC,STATX_ATTR_WRITE_ATOMIC,
AT_STATX_SYNC_TYPE,AT_STATX_FORCE_SYNC,AT_STATX_DONT_SYNC};
int (*native)(int,const char *,int,unsigned,struct statx *)=statx;
