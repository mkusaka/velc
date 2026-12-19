#ifndef VELC_SYS_SOCKET_H
#define VELC_SYS_SOCKET_H
#include <features.h>
#include <bits/types.h>
#include <bits/iovec.h>
#include <bits/timespec.h>
struct msghdr {
    void *msg_name;
    socklen_t msg_namelen;
    struct iovec *msg_iov;
    int msg_iovlen, __pad1;
    void *msg_control;
    socklen_t msg_controllen;
    int __pad2, msg_flags;
};
struct cmsghdr {
    socklen_t cmsg_len;
    int __pad1, cmsg_level, cmsg_type;
};
#ifdef _GNU_SOURCE
struct mmsghdr { struct msghdr msg_hdr; unsigned msg_len; };
#endif
#define SCM_RIGHTS 1
#define MSG_CMSG_CLOEXEC 1073741824
#define MSG_WAITFORONE 65536
#define CMSG_DATA(c) ((unsigned char *)((struct cmsghdr *)(c) + 1))
#define CMSG_ALIGN(n) (((size_t)(n) + 7U) & ~(size_t)7U)
#define CMSG_SPACE(n) (sizeof(struct cmsghdr) + CMSG_ALIGN(n))
#define CMSG_LEN(n) (sizeof(struct cmsghdr) + (size_t)(n))
#define CMSG_FIRSTHDR(m) ((m)->msg_controllen < sizeof(struct cmsghdr) ? (struct cmsghdr *)0 : (struct cmsghdr *)(m)->msg_control)
static inline struct cmsghdr *__velc_cmsg_next(const struct msghdr *h, const struct cmsghdr *c) {
    const unsigned long base=(unsigned long)h->msg_control;
    const unsigned long pos=(unsigned long)c;
    if (pos<base || pos-base>h->msg_controllen) return (struct cmsghdr *)0;
    const size_t available=h->msg_controllen-(pos-base);
    if (available < sizeof(*c) || c->cmsg_len < sizeof(*c)) return (struct cmsghdr *)0;
    const size_t skip=CMSG_ALIGN(c->cmsg_len);
    if (skip + sizeof(*c) >= available) return (struct cmsghdr *)0;
    return (struct cmsghdr *)((unsigned char *)h->msg_control+(pos-base)+skip);
}
#define CMSG_NXTHDR(h,c) __velc_cmsg_next((h),(c))
struct sockaddr { sa_family_t sa_family; char sa_data[14]; };
struct sockaddr_storage { sa_family_t ss_family; unsigned char __pad[118]; unsigned long __align; };
#define AF_UNSPEC 0
#define AF_UNIX 1
#define AF_LOCAL AF_UNIX
#define AF_INET 2
#define AF_INET6 10
#define PF_UNSPEC AF_UNSPEC
#define PF_UNIX AF_UNIX
#define PF_LOCAL AF_LOCAL
#define PF_INET AF_INET
#define PF_INET6 AF_INET6
#define SOCK_STREAM 1
#define SOCK_DGRAM 2
#define SOCK_RAW 3
#define SOCK_RDM 4
#define SOCK_SEQPACKET 5
#define SOCK_DCCP 6
#define SOCK_PACKET 10
#define SOCK_CLOEXEC 02000000
#define SOCK_NONBLOCK 04000
#define SOL_SOCKET 1
#define SO_DEBUG 1
#define SO_REUSEADDR 2
#define SO_TYPE 3
#define SO_ERROR 4
#define SO_DONTROUTE 5
#define SO_BROADCAST 6
#define SO_SNDBUF 7
#define SO_RCVBUF 8
#define SO_KEEPALIVE 9
#define SO_OOBINLINE 10
#define SO_LINGER 13
#define SO_REUSEPORT 15
#define SO_RCVLOWAT 18
#define SO_SNDLOWAT 19
#define SO_RCVTIMEO 20
#define SO_SNDTIMEO 21
#define SO_ACCEPTCONN 30
#define SOMAXCONN 128
#define MSG_OOB 1
#define MSG_PEEK 2
#define MSG_DONTROUTE 4
#define MSG_CTRUNC 8
#define MSG_TRUNC 32
#define MSG_DONTWAIT 64
#define MSG_EOR 128
#define MSG_WAITALL 256
#define MSG_NOSIGNAL 16384
#define MSG_MORE 32768
#define SHUT_RD 0
#define SHUT_WR 1
#define SHUT_RDWR 2
struct linger { int l_onoff, l_linger; };
__VELC_BEGIN
int sockatmark(int);
int socket(int, int, int);
int socketpair(int, int, int, int [2]);
int connect(int, const struct sockaddr *, socklen_t);
int bind(int, const struct sockaddr *, socklen_t);
int listen(int, int);
int accept(int, struct sockaddr *__restrict, socklen_t *__restrict);
#ifdef _GNU_SOURCE
int accept4(int, struct sockaddr *__restrict, socklen_t *__restrict, int);
#endif
int getsockname(int, struct sockaddr *__restrict, socklen_t *__restrict);
int getpeername(int, struct sockaddr *__restrict, socklen_t *__restrict);
int getsockopt(int, int, int, void *__restrict, socklen_t *__restrict);
int setsockopt(int, int, int, const void *, socklen_t);
int shutdown(int, int);
ssize_t send(int, const void *, size_t, int);
ssize_t recv(int, void *, size_t, int);
ssize_t sendto(int, const void *, size_t, int, const struct sockaddr *, socklen_t);
ssize_t recvfrom(int, void *__restrict, size_t, int, struct sockaddr *__restrict, socklen_t *__restrict);
ssize_t sendmsg(int, const struct msghdr *, int);
ssize_t recvmsg(int, struct msghdr *, int);
#ifdef _GNU_SOURCE
int sendmmsg(int, struct mmsghdr *, unsigned, unsigned);
int recvmmsg(int, struct mmsghdr *, unsigned, unsigned, struct timespec *);
#endif
__VELC_END
#endif
