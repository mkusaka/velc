#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#define _LARGEFILE64_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>
#ifdef __cplusplus
#define SA static_assert
#define ALIGN alignof
#else
#define SA _Static_assert
#define ALIGN _Alignof
#endif
SA(POSIX_CLOSE_RESTART==0,"close flags spelling");
SA(F_ULOCK==0&&F_LOCK==1&&F_TLOCK==2&&F_TEST==3,"lockf commands");
SA(sizeof(struct flock)==32&&ALIGN(struct flock)==8,"flock ABI");
SA(offsetof(struct flock,l_whence)==2&&offsetof(struct flock,l_start)==8&&
    offsetof(struct flock,l_len)==16&&offsetof(struct flock,l_pid)==24,"flock field ABI");
static void must_at(int ok,int at){if(!ok){fprintf(stderr,"lock test line %d errno %d\n",at,errno);_exit(91);}}
#define must(x) must_at(!!(x),__LINE__)
static void position(int f,off_t n){must(lseek(f,n,SEEK_SET)==n);}
static void token(int f,char c){must(write(f,&c,1)==1);}
static void receive(int f,char c){char v=0;must(read(f,&v,1)==1&&v==c);}
static void operation(int f,int op,off_t len,int result,int error){
    errno=73;
    must(lockf64(f,op,len)==result&&errno==error);
}
int main(void){
    alarm(6);
    operation(-1,99,1,-1,EINVAL);
    operation(-1,F_TEST,1,-1,EBADF);
    int p=open("self-owned",O_RDWR|O_CREAT|O_EXCL|O_CLOEXEC,0600);
    must(p>=0);
    int q=open("self-owned",O_RDWR|O_CLOEXEC);
    must(q>=0&&unlink("self-owned")==0&&ftruncate(p,128)==0);
    int a[2],b[2];
    must(pipe(a)==0&&pipe(b)==0);
    pid_t child=fork();
    must(child>=0);
    if(child==0){
        alarm(4);
        must(close(p)==0&&close(a[1])==0&&close(b[0])==0);
        receive(a[0],'w');
        position(q,15); operation(q,F_TEST,1,0,73);
        position(q,16); operation(q,F_TEST,1,-1,EACCES);
        operation(q,F_TLOCK,1,-1,EAGAIN);
        position(q,32); operation(q,F_TLOCK,1,0,73);
        operation(q,F_ULOCK,1,0,73);
        position(q,16);
        token(b[1],'b');
        operation(q,F_LOCK,1,0,73);
        token(b[1],'a');
        operation(q,F_ULOCK,1,0,73);
        token(b[1],'u');
        receive(a[0],'r');
        position(q,80); operation(q,F_TEST,1,0,73);
        operation(q,F_TLOCK,1,-1,EAGAIN);
        position(q,((off_t)1)<<40); operation(q,F_TEST,1,-1,EACCES);
        position(q,95); operation(q,F_TEST,1,0,73);
        exit(0);
    }
    must(close(q)==0&&close(a[0])==0&&close(b[1])==0);
    position(p,0); operation(p,F_TLOCK,-1,-1,EINVAL);
    position(p,32); operation(p,F_TLOCK,-16,0,73);
    operation(p,F_TEST,-16,0,73);
    token(a[1],'w');
    receive(b[0],'b');
    struct pollfd poller={b[0],POLLIN,0};
    must(poll(&poller,1,25)==0);
    operation(p,F_ULOCK,-16,0,73);
    receive(b[0],'a');receive(b[0],'u');
    struct flock shared={F_RDLCK,SEEK_SET,80,1,0};
    must(fcntl(p,F_SETLK,&shared)==0);
    position(p,96); operation(p,F_TLOCK,0,0,73);
    token(a[1],'r');
    int status=0;
    must(waitpid(child,&status,0)==child&&WIFEXITED(status)&&WEXITSTATUS(status)==0);
    operation(p,F_ULOCK,0,0,73);
    position(p,80);operation(p,F_ULOCK,1,0,73);
    errno=73;
    must(posix_close(p,INT_MIN)==0&&errno==73);
    errno=0;
    must(fcntl(p,F_GETFD)==-1&&errno==EBADF);
    must(posix_close(p,POSIX_CLOSE_RESTART)==-1&&errno==EBADF);
    must(close(a[1])==0&&close(b[0])==0);
    puts("lockf: signed range, blocked waiter, foreign-reader test, tail range, exact errno; posix_close ignored flags");
    return 0;
}
