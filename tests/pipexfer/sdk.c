#include <fcntl.h>
#include <stddef.h>
#ifdef _GNU_SOURCE
const unsigned long layout[]={SPLICE_F_MOVE,SPLICE_F_NONBLOCK,SPLICE_F_MORE,
SPLICE_F_GIFT,sizeof(struct iovec),__alignof__(struct iovec),offsetof(struct iovec,iov_base),
offsetof(struct iovec,iov_len),sizeof(off_t),sizeof(size_t),sizeof(ssize_t)};
ssize_t (*p0)(int,off_t *,int,off_t *,size_t,unsigned)=splice;
ssize_t (*p1)(int,int,size_t,unsigned)=tee;
ssize_t (*p2)(int,const struct iovec *,size_t,unsigned)=vmsplice;
#else
#ifdef SPLICE_F_MOVE
#error incorrectly exposed without GNU features
#endif
static const int splice=0,tee=0,vmsplice=0;
const int *p[]={&splice,&tee,&vmsplice};
#endif
