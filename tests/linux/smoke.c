#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

_Static_assert(sizeof(struct pollfd) == 8 &&
    offsetof(struct pollfd,revents) == 6 && sizeof(nfds_t) == 8, "poll ABI");
_Static_assert(sizeof(long) == 8 && sizeof(off_t) == 8, "LP64");
_Static_assert(PATH_MAX == 4096 && _SC_PAGESIZE == 30 && F_DUPFD_CLOEXEC == 1030, "header constants");

extern void test_restorer(void);
__asm__(".text\n.hidden test_restorer\n.type test_restorer,@function\n"
        "test_restorer:\nmov $15,%rax\nsyscall\nud2\n"
        ".size test_restorer,.-test_restorer\n");
static volatile sig_atomic_t saw_alarm;
static void catch_alarm(int signo) { saw_alarm = signo; }

static int check_paths(const char *cwd) {
    if (chdir(cwd)) return 70;
    char p[PATH_MAX], want[PATH_MAX], before[PATH_MAX];
    errno=141;
    if (getcwd(p,sizeof p) != p || strcmp(p,cwd) || errno != 141) return 71;
    char *allocated=getcwd(NULL,0);
    if (!allocated || strcmp(allocated,cwd)) return 72;
    free(allocated);
    if (getcwd(p,0) || errno != EINVAL || getcwd(p,1) || errno != ERANGE) return 73;
    if (mkdir("dir",0700) || mkdir("base",0700)) return 74;
    int fd=open("dir/file",O_CREAT|O_EXCL|O_WRONLY,0600);
    if (fd < 0 || close(fd) || symlink("../dir","base/to") || symlink("dir/file","entry")
        || symlink("loop-b","loop-a") || symlink("loop-a","loop-b") || symlink("missing","bad")) return 75;
    strcpy(want,cwd); strcat(want,"/dir/file");
    if (realpath("base/to/./../dir//file",p) != p || strcmp(p,want)
        || realpath("entry",p) != p || strcmp(p,want)) return 76;
    allocated=realpath("./dir/file",NULL);
    if (!allocated || strcmp(allocated,want)) return 77;
    free(allocated);
    if (realpath("//tmp/",p)!=p || strcmp(p,"//tmp")) return 78;
    if (realpath("///tmp//.",p)!=p || strcmp(p,"/tmp")) return 79;
    strcpy(before,"unchanged"); strcpy(p,before);
    if (realpath("dir/file/.",p) || errno != ENOTDIR || strcmp(p,before)
        || realpath("entry/",p) || errno != ENOTDIR || strcmp(p,before)
        || realpath("bad",p) || errno != ENOENT
        || realpath("",p) || errno != ENOENT
        || realpath("loop-a",p) || errno != ELOOP) return 80;
    char oversized[PATH_MAX+1];
    memset(oversized,'x',PATH_MAX); oversized[PATH_MAX]=0;
    if (realpath(oversized,p) || errno != ENAMETOOLONG) return 81;
    return 0;
}

static int check_map(void) {
    const long page=sysconf(_SC_PAGESIZE);
    errno=142;
    if (page!=4096 || sysconf(_SC_CLK_TCK)!=100 || sysconf(_SC_OPEN_MAX)<=2 ||
        sysconf(_SC_NPROCESSORS_ONLN)<1 || sysconf(_SC_IOV_MAX)!=1024 ||
        sysconf(_SC_GETPW_R_SIZE_MAX)!=-1 || errno!=142 || sysconf(-1)!=-1 || errno!=EINVAL) return 82;
    if (sysconf(_SC_MINSIGSTKSZ)<2048 || sysconf(_SC_SIGSTKSZ)-sysconf(_SC_MINSIGSTKSZ)!=6144) return 83;
    unsigned char *m=mmap(NULL,2*page,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (m==MAP_FAILED || m[0]!=0 || m[page]!=0) return 84;
    m[1]=88;
    if (mprotect(m+1,2,PROT_READ) || m[1]!=88 ||
        /* A length that wraps around names no page. */
        mprotect(m,(size_t)-1,PROT_NONE) || m[1]!=88 ||
        mprotect(m+1,2,PROT_READ|PROT_WRITE) || munmap(m,2*page)) return 85;
    if (mmap(NULL,page,PROT_READ,MAP_PRIVATE|MAP_ANONYMOUS,-1,1)!=MAP_FAILED || errno!=EINVAL ||
        mmap(NULL,PTRDIFF_MAX,PROT_READ,MAP_PRIVATE|MAP_ANONYMOUS,-1,0)!=MAP_FAILED || errno!=ENOMEM) return 86;
    const int fd=open("offset-test",O_CREAT|O_EXCL|O_RDWR,0600);
    if (fd<0 || !page || ftruncate(fd,2*page) || pwrite(fd,"x",1,page)!=1) return 87;
    m=(unsigned char *)syscall(SYS_mmap,0L,page,(long)PROT_READ,(long)MAP_PRIVATE,(long)fd,page);
    if (m==MAP_FAILED || m[0]!='x' || munmap(m,page) || close(fd)) return 88;
    if (syscall(SYS_getpid)!=getpid() || syscall(SYS_gettid)!=gettid() ||
        syscall(-1L)!=-1 || errno!=ENOSYS) return 89;
    return 0;
}

static int check_fds_and_pause(void) {
    int fds[2];
    if (pipe(fds)) return 90;
    int ff=fcntl(fds[0],F_GETFL);
    if (ff<0 || fcntl(fds[0],F_SETFL,ff|O_NONBLOCK) || !(fcntl(fds[0],F_GETFL)&O_NONBLOCK))
        return 91;
    int fd=fcntl(fds[0],F_DUPFD_CLOEXEC,20);
    if (fd<20 || !(fcntl(fd,F_GETFD)&FD_CLOEXEC) || close(fd)) return 92;
    if (fcntl(fds[0],F_SETOWN,getpid()) || fcntl(fds[0],F_GETOWN)!=getpid())
        return 93;
    errno=143;
    struct pollfd p={.fd=fds[0],.events=POLLIN}, q={.fd=-1,.events=POLLIN,.revents=-1};
    if (poll(&q,1,0)!=0 || q.revents!=0 || poll(&p,1,0)!=0 || p.revents ||
        write(fds[1],"x",1)!=1 || poll(&p,1,100)!=1 || !(p.revents&POLLIN) ||
        close(fds[0]) || close(fds[1]) || errno!=143) return 94;
    if (fcntl(-1,F_GETFD)!=-1 || errno!=EBADF) return 95;
    struct kernel_sigaction {
        void (*handler)(int);
        unsigned long flags;
        void (*restorer)(void);
        unsigned long mask;
    } action = {catch_alarm,0x04000000UL,test_restorer,0};
    if (syscall(SYS_rt_sigaction,(long)SIGALRM,&action,0L,8L)!=0 ||
        syscall(SYS_alarm,1L)!=0 || pause()!=-1 || errno!=EINTR || saw_alarm!=SIGALRM) return 96;
    return 0;
}

int main(int argc,char **argv) {
    if (argc!=2) return 69;
    int r;
    if ((r=check_paths(argv[1])) || (r=check_map()) || (r=check_fds_and_pause())) return r;
    static const char s[]="Linux extras: paths, mmap, variadic ABI, fcntl, poll and pause passed\n";
    if (write(1,s,sizeof s-1)!=(ssize_t)(sizeof s-1)) return 97;
    return 27;
}
