#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
#include <time.h>
_Static_assert(sizeof(struct msghdr)==56 && sizeof(struct cmsghdr)==16 && sizeof(struct mmsghdr)==64,"ABI");
_Static_assert(offsetof(struct msghdr,msg_iovlen)==24 && offsetof(struct msghdr,msg_flags)==48 && offsetof(struct mmsghdr,msg_len)==56,"offsets");
int main(void){
 int p[2],s[2];if(pipe(p)||socketpair(AF_UNIX,SOCK_DGRAM,0,s))return 70;
 char a='Q',b=0;struct iovec x={&a,1},y={&b,1};
 union {struct cmsghdr align;unsigned char bytes[CMSG_SPACE(sizeof(int))];} c={0},d={0};
 struct msghdr h={.msg_iov=&x,.msg_iovlen=1,.msg_control=c.bytes,.msg_controllen=sizeof c.bytes};
 struct cmsghdr *f=CMSG_FIRSTHDR(&h);f->cmsg_len=CMSG_LEN(sizeof(int));f->cmsg_level=SOL_SOCKET;f->cmsg_type=SCM_RIGHTS;
 memcpy(CMSG_DATA(f),p,sizeof(int));h.__pad1=h.__pad2=f->__pad1=42;errno=141;
 struct msghdr r={.msg_iov=&y,.msg_iovlen=1,.msg_control=d.bytes,.msg_controllen=sizeof d.bytes,.__pad1=23,.__pad2=23};
 if(sendmsg(s[0],&h,0)!=1||recvmsg(s[1],&r,MSG_CMSG_CLOEXEC)!=1||b!='Q'||errno!=141||h.__pad1!=42||f->__pad1!=42||r.__pad1||r.__pad2)return 71;
 f=CMSG_FIRSTHDR(&r);if(!f||f->cmsg_type!=SCM_RIGHTS||f->cmsg_len!=CMSG_LEN(sizeof(int)))return 72;
 int fd;memcpy(&fd,CMSG_DATA(f),sizeof fd);
 if(!(fcntl(fd,F_GETFD)&FD_CLOEXEC)||write(p[1],"x",1)!=1||read(fd,&b,1)!=1||b!='x'||close(fd))return 73;
 struct mmsghdr tx[2]={{.msg_hdr={.msg_iov=&x,.msg_iovlen=1}},{.msg_hdr={.msg_iov=&x,.msg_iovlen=1}}};
 struct mmsghdr rx[2]={{.msg_hdr={.msg_iov=&y,.msg_iovlen=1}},{.msg_hdr={.msg_iov=&y,.msg_iovlen=1}}};
 struct timespec t={1,0};
 if(sendmmsg(-1,0,0,0)!=0||sendmmsg(s[0],tx,2,0)!=2||tx[0].msg_len!=1||tx[1].msg_len!=1||
 recvmmsg(s[1],rx,2,MSG_DONTWAIT,&t)!=2||rx[0].msg_len!=1||rx[1].msg_len!=1||b!='Q')return 74;
 t=(struct timespec){-1,0};
 if(recvmmsg(s[1],rx,1,MSG_DONTWAIT,&t)!=-1||errno!=EINVAL)return 75;
 h.msg_controllen=1057;
 if(sendmsg(s[0],&h,0)!=-1||errno!=ENOMEM)return 76;
 if(close(p[0])||close(p[1])||close(s[0])||close(s[1]))return 77;
 return 36;
}
