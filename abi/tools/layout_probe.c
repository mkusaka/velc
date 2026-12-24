/* Selected LP64 Linux userspace ABI declarations, not a complete header audit. */
#define _GNU_SOURCE 1
#include <errno.h>
#include <search.h>
#include <netdb.h>
#include <sys/ioctl.h>
#include <termios.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <pthread.h>
#include <setjmp.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/statfs.h>
#include <sys/statvfs.h>
#include <sys/types.h>
#include <sys/uio.h>
#include <time.h>

#define VALUE(key, number) printf("%s\t%lld\n", key, (long long)(number))
#define TYPE(T) do { VALUE("sizeof " #T, sizeof(T)); VALUE("alignof " #T, _Alignof(T)); } while (0)
#define FIELD(T, M) VALUE("offset " #T "." #M, offsetof(T, M))
#define CONST(X) VALUE("constant " #X, X)

int main(void) {
    TYPE(void *); TYPE(long); TYPE(long double); TYPE(size_t); TYPE(ssize_t);
    TYPE(time_t); TYPE(off_t); TYPE(ino_t); TYPE(dev_t); TYPE(mode_t);
    TYPE(jmp_buf); TYPE(sigjmp_buf); TYPE(siginfo_t); TYPE(sigset_t); TYPE(stack_t);
    TYPE(pthread_t); TYPE(pthread_attr_t); TYPE(pthread_mutex_t); TYPE(pthread_mutexattr_t);
    TYPE(pthread_cond_t); TYPE(pthread_rwlock_t); TYPE(pthread_barrier_t);
    TYPE(struct timespec); FIELD(struct timespec, tv_sec); FIELD(struct timespec, tv_nsec);
    TYPE(struct stat);
    FIELD(struct stat, st_dev); FIELD(struct stat, st_ino); FIELD(struct stat, st_nlink);
    FIELD(struct stat, st_mode); FIELD(struct stat, st_uid); FIELD(struct stat, st_gid);
    FIELD(struct stat, st_rdev); FIELD(struct stat, st_size); FIELD(struct stat, st_blocks);
    FIELD(struct stat, st_blksize); FIELD(struct stat, st_atim); FIELD(struct stat, st_mtim);
    FIELD(struct stat, st_ctim);
    TYPE(struct sigaction);
    FIELD(struct sigaction, sa_handler); FIELD(struct sigaction, sa_flags); FIELD(struct sigaction, sa_mask);
    TYPE(socklen_t); TYPE(struct sockaddr); TYPE(struct sockaddr_storage);
    TYPE(struct sockaddr_in); FIELD(struct sockaddr_in, sin_addr);
    TYPE(struct sockaddr_in6); FIELD(struct sockaddr_in6, sin6_scope_id);
    TYPE(struct iovec); FIELD(struct iovec, iov_len);
    TYPE(struct msghdr); FIELD(struct msghdr, msg_iovlen); FIELD(struct msghdr, msg_controllen);
    FIELD(struct msghdr, msg_flags);
    CONST(O_CREAT); CONST(O_CLOEXEC); CONST(O_NONBLOCK); CONST(AT_FDCWD);
    CONST(SA_SIGINFO); CONST(SIGUSR1); CONST(SIGRTMIN); CONST(SIGRTMAX);
    CONST(MAP_ANONYMOUS); CONST(MAP_PRIVATE); CONST(PROT_NONE); CONST(PROT_EXEC);
    CONST(AF_INET6); CONST(SOCK_CLOEXEC); CONST(SOL_SOCKET); CONST(SCM_RIGHTS);
    CONST(EAGAIN); CONST(ENOSYS); CONST(EOPNOTSUPP);
    TYPE(cc_t); TYPE(tcflag_t); TYPE(speed_t);
    TYPE(struct termios); FIELD(struct termios,c_iflag); FIELD(struct termios,c_oflag);
    FIELD(struct termios,c_cflag); FIELD(struct termios,c_lflag); FIELD(struct termios,c_line);
    FIELD(struct termios,c_cc); FIELD(struct termios,__c_ispeed); FIELD(struct termios,__c_ospeed);
    TYPE(struct winsize); FIELD(struct winsize,ws_row); FIELD(struct winsize,ws_col);
    FIELD(struct winsize,ws_xpixel); FIELD(struct winsize,ws_ypixel);
    TYPE(struct addrinfo); FIELD(struct addrinfo,ai_flags); FIELD(struct addrinfo,ai_family);
    FIELD(struct addrinfo,ai_socktype); FIELD(struct addrinfo,ai_protocol); FIELD(struct addrinfo,ai_addrlen);
    FIELD(struct addrinfo,ai_addr); FIELD(struct addrinfo,ai_canonname); FIELD(struct addrinfo,ai_next);
    CONST(AI_PASSIVE); CONST(AI_CANONNAME); CONST(AI_NUMERICHOST); CONST(AI_NUMERICSERV); CONST(AI_V4MAPPED);
    CONST(NI_NUMERICHOST); CONST(NI_NAMEREQD); CONST(EAI_NONAME); CONST(EAI_OVERFLOW);
    CONST(B9600); CONST(B115200); CONST(CSIZE); CONST(TCSANOW); CONST(TIOCSPTLCK);
    TYPE(fsid_t); TYPE(fsblkcnt_t); TYPE(fsfilcnt_t);
    TYPE(struct statfs);
    FIELD(struct statfs,f_type);
    FIELD(struct statfs,f_bsize);
    FIELD(struct statfs,f_blocks);
    FIELD(struct statfs,f_bfree);
    FIELD(struct statfs,f_bavail);
    FIELD(struct statfs,f_files);
    FIELD(struct statfs,f_ffree);
    FIELD(struct statfs,f_fsid);
    FIELD(struct statfs,f_namelen);
    FIELD(struct statfs,f_frsize);
    FIELD(struct statfs,f_flags);
    FIELD(struct statfs,f_spare);
    TYPE(struct statvfs);
    FIELD(struct statvfs,f_bsize);
    FIELD(struct statvfs,f_frsize);
    FIELD(struct statvfs,f_blocks);
    FIELD(struct statvfs,f_bfree);
    FIELD(struct statvfs,f_bavail);
    FIELD(struct statvfs,f_files);
    FIELD(struct statvfs,f_ffree);
    FIELD(struct statvfs,f_favail);
    FIELD(struct statvfs,f_fsid);
    FIELD(struct statvfs,f_flag);
    FIELD(struct statvfs,f_namemax);
    FIELD(struct statvfs,f_type);
    FIELD(struct statvfs,__reserved);
    CONST(ST_RDONLY); CONST(ST_NOSUID); CONST(ST_NOEXEC); CONST(ST_RELATIME);
    TYPE(ENTRY); FIELD(ENTRY,key); FIELD(ENTRY,data); TYPE(ACTION); TYPE(VISIT);
    CONST(FIND); CONST(ENTER); CONST(preorder); CONST(postorder); CONST(endorder); CONST(leaf);
    TYPE(struct hsearch_data); FIELD(struct hsearch_data,__tab); FIELD(struct hsearch_data,__unused1); FIELD(struct hsearch_data,__unused2);
    TYPE(struct qelem); FIELD(struct qelem,q_forw); FIELD(struct qelem,q_back); FIELD(struct qelem,q_data);
    CONST(CLOCK_REALTIME); CONST(CLOCK_MONOTONIC);
    return 0;
}
