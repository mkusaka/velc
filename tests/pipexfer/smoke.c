#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#define REQ(x) do { if (!(x)) { fprintf(stderr,"pipexfer line %d errno %d\n",__LINE__,errno); return 1; } } while(0)
int main(void)
{
    char srcname[]="./pipe-src-XXXXXX", dstname[]="./pipe-dst-XXXXXX";
    int p[2], q[2];
    char b[16]={0};
    off_t si=2, so=3;
    static char vmdata[]="borrowed";
    struct iovec vec[2] = {{vmdata,3},{vmdata+3,5}};
    REQ(pipe2(p,O_NONBLOCK|O_CLOEXEC)==0 && pipe2(q,O_NONBLOCK|O_CLOEXEC)==0);
    int in=mkstemp(srcname);
    REQ(in>=0 && unlink(srcname)==0);
    int out=mkstemp(dstname);
    REQ(out>=0 && unlink(dstname)==0);
    REQ(write(in,"0123456789",10)==10 && lseek(in,7,SEEK_SET)==7);
    errno=72;
    REQ(splice(in,&si,p[1],0,5,SPLICE_F_NONBLOCK)==5 && si==7 && errno==72 &&
        lseek(in,0,SEEK_CUR)==7);
    errno=73;
    REQ(tee(p[0],q[1],4,SPLICE_F_NONBLOCK)==4 && errno==73 &&
        read(q[0],b,4)==4 && !memcmp(b,"2345",4));
    REQ(splice(p[0],0,out,&so,5,SPLICE_F_MOVE|SPLICE_F_NONBLOCK)==5 &&
        so==8 && lseek(out,0,SEEK_CUR)==0 &&
        read(out,b,8)==8 && !memcmp(b,"\0\0\00023456",8));
    REQ(tee(p[0],q[1],1,SPLICE_F_NONBLOCK)==-1 && errno==EAGAIN);
    REQ(splice(p[0],0,out,0,1,SPLICE_F_NONBLOCK)==-1 && errno==EAGAIN);
    REQ(tee(p[0],q[1],0,SPLICE_F_NONBLOCK)==0);
    /* The backing array outlives both pipes and their references. No GIFT. */
    errno=74;
    REQ(vmsplice(p[1],vec,2,SPLICE_F_NONBLOCK)==8 && errno==74);
    REQ(tee(p[0],q[1],8,SPLICE_F_NONBLOCK)==8);
    REQ(read(p[0],b,8)==8 && !memcmp(b,vmdata,8));
    REQ(read(q[0],b,8)==8 && !memcmp(b,vmdata,8));
    REQ(tee(-1,q[1],1,0)==-1 && errno==EBADF);
    REQ(vmsplice(-1,vec,1,0)==-1 && errno==EBADF);
    REQ(splice(in,0,out,0,1,0)==-1 && errno==EINVAL);
    REQ(splice(in,0,p[1],&so,1,SPLICE_F_NONBLOCK)==-1 && errno==ESPIPE);
    REQ(!close(in) && !close(out) && !close(p[0]) && !close(p[1]) &&
        !close(q[0]) && !close(q[1]));
    puts("pipexfer offsets, duplicated buffers, borrowed vectors and errno passed");
    return 92;
}
