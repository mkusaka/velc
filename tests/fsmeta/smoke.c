#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
#include <utime.h>

_Static_assert(sizeof(uid_t)==4 && sizeof(gid_t)==4 && sizeof(time_t)==8,"native metadata widths");
_Static_assert(sizeof(struct timeval)==16 && offsetof(struct timeval,tv_usec)==8,"timeval ABI");
_Static_assert(sizeof(struct timespec)==16 && offsetof(struct timespec,tv_nsec)==8,"timespec ABI");
_Static_assert(sizeof(struct utimbuf)==16 && offsetof(struct utimbuf,modtime)==8,"utimbuf ABI");

static int wall_value(const struct stat *st, time_t a,long an,time_t m,long mn) {
    return st->st_atim.tv_sec==a && st->st_atim.tv_nsec==an &&
           st->st_mtim.tv_sec==m && st->st_mtim.tv_nsec==mn;
}
static int owner_ops(int dir,int fd) {
    uid_t uid=getuid();
    gid_t gid=getgid();
    const uid_t unchanged_uid=(uid_t)-1;
    const gid_t unchanged_gid=(gid_t)-1;
    struct stat actual;
    errno=147;
    if (chown("item",uid,gid)||fchown(fd,uid,gid)||
        fchownat(dir,"item",unchanged_uid,unchanged_gid,0)||
        fstat(fd,&actual)||actual.st_uid!=uid||actual.st_gid!=gid||errno!=147) return 70;
    if (symlink("nonexistent","broken") || lchown("broken",uid,gid) ||
        fchownat(dir,"broken",unchanged_uid,unchanged_gid,AT_SYMLINK_NOFOLLOW)||
        lstat("broken",&actual)||!S_ISLNK(actual.st_mode)||actual.st_uid!=uid||actual.st_gid!=gid||
        chown("broken",uid,gid)!=-1||errno!=ENOENT||
        fchownat(dir,"broken",uid,gid,0)!=-1||errno!=ENOENT) return 71;
    int pathfd=openat(dir,"item",O_PATH);
    if (pathfd<0) return 72;
    int high=fcntl(pathfd,F_DUPFD_CLOEXEC,117);
    if(high<117||close(pathfd)||syscall(SYS_fchown,(long)high,(unsigned long)uid,(unsigned long)gid)!=-1||
        errno!=EBADF||fchown(high,uid,gid)||close(high)||
        fchownat(fd,"",unchanged_uid,unchanged_gid,AT_EMPTY_PATH)) return 73;
    if(fchown(-1,uid,gid)!=-1||errno!=EBADF||fchownat(-1,"item",uid,gid,0)!=-1||errno!=EBADF)
        return 74;
    return 0;
}
static int time_ops(int dir,int fd) {
    struct stat actual;
    const struct utimbuf sec={.actime=1700000001,.modtime=1700000002};
    if(utime("item",&sec)||fstat(fd,&actual)||!wall_value(&actual,1700000001,0,1700000002,0)) return 75;
    const struct timeval micro[2]={{1700000011,123456},{1700000012,999999}};
    if(utimes("item",micro)||fstat(fd,&actual)||!wall_value(&actual,1700000011,123456000,1700000012,999999000)) return 76;
    struct timeval fd_values[2]={{1700000021,0},{1700000022,1}};
    if(futimes(fd,fd_values)||fstat(fd,&actual)||!wall_value(&actual,1700000021,0,1700000022,1000)) return 77;
    if(futimesat(dir,"item",micro)||fstat(fd,&actual)||!wall_value(&actual,1700000011,123456000,1700000012,999999000)) return 78;
    const struct timespec nanos[2]={{0,UTIME_OMIT},{1700000032,42}};
    if(futimens(fd,nanos)||fstat(fd,&actual)||!wall_value(&actual,1700000011,123456000,1700000032,42)) return 79;
    if(lutimes("broken",micro)||lstat("broken",&actual)||!wall_value(&actual,1700000011,123456000,1700000012,999999000)||
       utimes("broken",micro)!=-1||errno!=ENOENT||
       fstat(fd,&actual)||!wall_value(&actual,1700000011,123456000,1700000032,42)) return 80;
    struct timeval bad[2]={{1700000099,1000000},{1700000100,0}};
    if(utimes("item",bad)!=-1||errno!=EINVAL||
       futimes(fd,bad)!=-1||errno!=EINVAL||lutimes("broken",bad)!=-1||errno!=EINVAL||
       fstat(fd,&actual)||!wall_value(&actual,1700000011,123456000,1700000032,42)) return 81;
    bad[0].tv_usec=-1;
    if(utimes("item",bad)!=-1||errno!=EINVAL||futimesat(dir,"item",bad)!=-1||errno!=EINVAL||
       futimes(-1,micro)!=-1||errno!=EBADF) return 82;
    time_t wall=time(NULL);
    if(wall==-1||futimes(fd,NULL)||fstat(fd,&actual)||actual.st_mtim.tv_sec<wall-2||
        lutimes("broken",NULL)||lstat("broken",&actual)||actual.st_mtim.tv_sec<wall-2||
        utime("item",NULL)||fstat(fd,&actual)||actual.st_mtim.tv_sec<wall-2) return 83;
    const struct timeval negative[2]={{-123,100000},{-122,200000}};
    if(utimes("item",negative)||fstat(fd,&actual)||!wall_value(&actual,-123,100000000,-122,200000000)) return 84;
    return 0;
}

int main(int argc,char **argv) {
    if(argc!=2||chdir(argv[1])) return 69;
    int dir=open(".",O_RDONLY|O_DIRECTORY);
    int fd=open("item",O_RDWR|O_CREAT|O_EXCL,0600);
    if(dir<0||fd<0||write(fd,"owned fixture",13)!=13) return 85;
    int r=owner_ops(dir,fd);
    if(r) return r;
    r=time_ops(dir,fd);
    if(r) return r;
    errno=146;
    if(fdatasync(fd)||fsync(fd)||errno!=146||fdatasync(-1)!=-1||errno!=EBADF||
       fsync(-1)!=-1||errno!=EBADF||close(fd)||close(dir)) return 86;
    static const char ok[]="fixture ownership, fd flush, timeval and signed timestamps matched\n";
    if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 87;
    return 31;
}
