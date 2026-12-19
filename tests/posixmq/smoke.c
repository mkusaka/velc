#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <mqueue.h>
#include <stdio.h>
#include <string.h>
#include <sys/random.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

static char name[100];
static int owner = -1, linked, other = -1;
static int fail(int line)
{
    int e=errno;
    if(linked) mq_unlink(name);
    if(owner>=0) mq_close(owner);
    if(other>=0) mq_close(other);
    fprintf(stderr,"mq fixture line %d errno %d\n",line,e);
    return 1;
}
#define REQ(x) do { if (!(x)) return fail(__LINE__); } while(0)
int main(void)
{
    unsigned long long cookie;
    struct mq_attr config={.mq_maxmsg=2,.mq_msgsize=32}, attr;
    struct stat st;
    const struct timespec expired={0,0}, invalid={0,1000000000};
    char data[35];
    unsigned p=0;
    int status;
    REQ(getrandom(&cookie,sizeof cookie,0)==sizeof cookie);
    REQ(snprintf(name,sizeof name,"/velc-owned-mq-%ld-%llx",(long)getpid(),cookie)>0);
    umask(0077);
    errno=77;
    owner=mq_open(name,O_RDWR|O_CREAT|O_EXCL|O_NONBLOCK,0666U,&config);
    linked=owner>=0;
    REQ(linked && errno==77);
    REQ(fcntl(owner,F_GETFD)==FD_CLOEXEC && !fstat(owner,&st) && (st.st_mode&0777)==0600);
    errno=0;
    REQ(mq_open(name,O_CREAT|O_EXCL|O_RDWR,0600U,&config)==-1 && errno==EEXIST);
    other=mq_open(name+1,O_RDWR);
    REQ(other>=0 && fcntl(other,F_GETFD)==FD_CLOEXEC);
    REQ(mq_getattr(owner,&attr)==0 && attr.mq_flags==O_NONBLOCK &&
        attr.mq_maxmsg==2 && attr.mq_msgsize==32 && attr.mq_curmsgs==0);
    REQ(mq_getattr(other,&attr)==0 && attr.mq_flags==0);
    REQ(mq_timedreceive(other,data,32,&p,&expired)==-1 && errno==ETIMEDOUT);
    REQ(mq_timedreceive(other,data,32,&p,&invalid)==-1 && errno==EINVAL);
    REQ(mq_receive(owner,data,32,&p)==-1 && errno==EAGAIN);
    REQ(mq_send(owner,"abc",3,1)==0 && mq_timedsend(other,"XYZ",3,8,&expired)==0);
    REQ(mq_send(owner,"a",1,0)==-1 && errno==EAGAIN);
    REQ(mq_timedsend(other,"z",1,0,&expired)==-1 && errno==ETIMEDOUT);
    REQ(mq_send(owner,data,33,0)==-1 && errno==EMSGSIZE);
    REQ(mq_receive(owner,data,3,&p)==-1 && errno==EMSGSIZE);
    memset(data,'!',sizeof data);
    errno=88;
    REQ(mq_timedreceive(other,data,32,&p,&expired)==3 && p==8 &&
        !memcmp(data,"XYZ!",4) && data[32]=='!' && errno==88);
    REQ(mq_receive(owner,data,32,&p)==3 && p==1 && !memcmp(data,"abc!",4));
    config.mq_flags=O_NONBLOCK;
    REQ(mq_setattr(other,&config,&attr)==0 && attr.mq_flags==0 &&
        mq_getattr(other,&attr)==0 && attr.mq_flags==O_NONBLOCK);
    config.mq_flags=1;
    REQ(mq_setattr(other,&config,0)==-1 && errno==EINVAL);

    /* Once unlinked, no mutation by name; the inherited descriptor keeps
       our exclusive queue alive until the final close. */
    errno=89;
    REQ(mq_unlink(name+1)==0 && errno==89);
    linked=0;
    pid_t pid=fork();
    REQ(pid>=0);
    if(pid==0) _exit(mq_send(other,"child",5,3)!=0);
    REQ(waitpid(pid,&status,0)==pid && WIFEXITED(status) && WEXITSTATUS(status)==0);
    REQ(mq_receive(owner,data,32,&p)==5 && p==3 && !memcmp(data,"child!",6));
    REQ(!mq_close(owner)); owner=-1;
    REQ(!mq_close(other)); other=-1;
    REQ(mq_close(-1)==-1 && errno==EBADF);
    REQ(mq_getattr(-1,&attr)==-1 && errno==EBADF);
    REQ(mq_open("/",O_RDONLY)==-1 && errno==ENOENT);
    REQ(mq_open("//",O_RDONLY)==-1 && errno==EACCES);
    REQ(mq_unlink("//")==-1 && errno==EACCES);
    puts("POSIX mq owned queue fd, modes, deadlines, priority and fork passed");
    return 91;
}
