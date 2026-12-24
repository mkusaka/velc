#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/types.h>
#include <unistd.h>

extern int __real_close(int);
extern off_t __real_lseek(int,off_t,int);
extern void __real_free(void *);
static void *target;
static int marked=-1,tracked_close,tracked_free,close_before_free,fail_close,fail_seek,seek_calls;
static int requested_whence;
static off_t requested_offset;
int __wrap_close(int fd) {
    int r=__real_close(fd);
    if (fd==marked) {
        tracked_close++;
        if (fail_close && r==0) { errno=EIO; return -1; }
    }
    return r;
}
off_t __wrap_lseek(int fd,off_t offset,int whence) {
    if (fd==marked) {
        seek_calls++;
        requested_offset=offset;
        requested_whence=whence;
        if (fail_seek) { errno=EINVAL; return -1; }
    }
    return __real_lseek(fd,offset,whence);
}
void __wrap_free(void *p) {
    if (p && p==target) { tracked_free++; close_before_free=tracked_close; }
    __real_free(p);
}

int main(int argc,char **argv) {
    if (argc!=2) return 110;
    DIR *d=opendir(argv[1]);
    if (!d) return 111;
    marked=dirfd(d);
    target=d;
    if (marked<0 || !readdir(d)) return 112;
    const long cookie=telldir(d);
    fail_seek=1;
    errno=0;
    seekdir(d,cookie);
    if (seek_calls!=1 || requested_whence!=SEEK_SET || requested_offset!=cookie ||
         errno!=EINVAL || telldir(d)!=-1 || dirfd(d)!=marked) return 113;
    errno=0;
    rewinddir(d);
    if (seek_calls!=2 || requested_whence!=SEEK_SET || requested_offset!=0 ||
         errno!=EINVAL || telldir(d)!=0 || dirfd(d)!=marked) return 114;
    fail_seek=0;
    errno=142;
    rewinddir(d);
    if (seek_calls!=3 || telldir(d)!=0 || !readdir(d) || errno!=142) return 115;
    fail_close=1;
    errno=0;
    if (closedir(d)!=-1 || errno!=EIO || tracked_close!=1 || tracked_free!=1 || close_before_free!=1)
        return 116;
    target=NULL;
    if (fcntl(marked,F_GETFD)!=-1 || errno!=EBADF) return 117;
    static const char ok[]="close failure consumed once; seek/rewind failure state matched\n";
    if (write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 118;
    return 30;
}
