#include <mqueue.h>
#include <stddef.h>
#include <time.h>
const unsigned long cases[]={sizeof(mqd_t),sizeof(struct mq_attr),__alignof__(struct mq_attr),
offsetof(struct mq_attr,mq_flags),offsetof(struct mq_attr,mq_maxmsg),offsetof(struct mq_attr,mq_msgsize),
offsetof(struct mq_attr,mq_curmsgs),offsetof(struct mq_attr,__unused),sizeof(struct timespec)};
int (*p0)(mqd_t)=mq_close;
int (*p1)(mqd_t,struct mq_attr *)=mq_getattr;
mqd_t (*p2)(const char *,int,...)=mq_open;
ssize_t (*p3)(mqd_t,char *,size_t,unsigned *)=mq_receive;
int (*p4)(mqd_t,const char *,size_t,unsigned)=mq_send;
int (*p5)(mqd_t,const struct mq_attr *,struct mq_attr *)=mq_setattr;
ssize_t (*p6)(mqd_t,char *,size_t,unsigned *,const struct timespec *)=mq_timedreceive;
int (*p7)(mqd_t,const char *,size_t,unsigned,const struct timespec *)=mq_timedsend;
int (*p8)(const char *)=mq_unlink;
