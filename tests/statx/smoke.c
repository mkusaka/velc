#define _GNU_SOURCE
#include <sys/stat.h>
#include <sys/sysmacros.h>
#include <fcntl.h>
#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define REQ(x) do {if (!(x)){fprintf(stderr,"statx line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int same(struct statx *x,struct stat *s)
{
    return (x->stx_mask&STATX_BASIC_STATS)==STATX_BASIC_STATS &&
        x->stx_ino==s->st_ino && x->stx_mode==s->st_mode &&
        x->stx_uid==s->st_uid && x->stx_gid==s->st_gid && x->stx_nlink==s->st_nlink &&
        x->stx_size==(uint64_t)s->st_size && x->stx_blocks==(uint64_t)s->st_blocks &&
        x->stx_blksize==(uint32_t)s->st_blksize &&
        x->stx_dev_major==major(s->st_dev) && x->stx_dev_minor==minor(s->st_dev) &&
        x->stx_rdev_major==major(s->st_rdev) && x->stx_rdev_minor==minor(s->st_rdev) &&
        x->stx_atime.tv_sec==s->st_atim.tv_sec && x->stx_atime.tv_nsec==s->st_atim.tv_nsec &&
        x->stx_mtime.tv_sec==s->st_mtim.tv_sec && x->stx_mtime.tv_nsec==s->st_mtim.tv_nsec &&
        x->stx_ctime.tv_sec==s->st_ctim.tv_sec && x->stx_ctime.tv_nsec==s->st_ctim.tv_nsec;
}
int main(void)
{
    char name[]="./owned-statx-XXXXXX";
    unsigned char zero[256]={0};
    struct {unsigned long first; struct statx data; unsigned long last;} c={71,{0},72};
    struct stat s;
    const struct timespec times[2]={{419,123456789},{492,987654321}};
    int fd=mkstemp(name);
    REQ(fd>=0 && unlink(name)==0);
    REQ(ftruncate(fd,321)==0 && futimens(fd,times)==0 && fstat(fd,&s)==0);
    memset(&c.data,0xA5,sizeof c.data);
    errno=73;
    REQ(statx(fd,"",AT_EMPTY_PATH,STATX_BASIC_STATS,&c.data)==0 && errno==73 &&
        c.first==71 && c.last==72 && same(&c.data,&s));
#ifdef VELC_TEST_LEGACY
    REQ(c.data.stx_mask==STATX_BASIC_STATS &&
        !memcmp((char *)&c.data+offsetof(struct statx,stx_mnt_id),zero,112) &&
        !memcmp(&c.data.stx_btime,zero,sizeof c.data.stx_btime) &&
        !c.data.stx_attributes && !c.data.stx_attributes_mask);
#endif
    memset(&c.data,0,sizeof c.data);
    REQ(statx(-1,"",AT_EMPTY_PATH,STATX_BASIC_STATS,&c.data)==-1 && errno==EBADF &&
        !memcmp(&c.data,zero,sizeof c.data));
    REQ(symlink("no-ambient-target","owned-link")==0 &&
        lstat("owned-link",&s)==0 && S_ISLNK(s.st_mode));
    REQ(statx(AT_FDCWD,"owned-link",AT_SYMLINK_NOFOLLOW,STATX_BASIC_STATS,&c.data)==0 &&
        same(&c.data,&s) && S_ISLNK(c.data.stx_mode));
    memset(&c.data,0,sizeof c.data);
    REQ(statx(AT_FDCWD,"owned-link",0,STATX_BASIC_STATS,&c.data)==-1 && errno==ENOENT &&
        !memcmp(&c.data,zero,sizeof c.data));
    REQ(unlink("owned-link")==0 && !close(fd));
    puts("statx native layout, owned type/size/time/device fields and errors passed");
    return 94;
}
