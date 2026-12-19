#define _GNU_SOURCE
#include <pthread.h>
#include <errno.h>
#include <unistd.h>
#include <string.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <signal.h>
extern pid_t _Fork(void);
#define CK(x) do{if(!(x)){fprintf(stderr,"line %d %s errno %d\n",__LINE__,#x,errno);return 1;}}while(0)
struct obs{char order[8];unsigned n,pr,pa,ch,mask_errors;};
static _Thread_local struct obs tr;
static void store(char c){if(tr.n<sizeof tr.order)tr.order[tr.n++]=c;}
static void mask(char c){sigset_t s;sigprocmask(SIG_SETMASK,NULL,&s);if(sigismember(&s,SIGUSR1)!=1 || sigismember(&s,SIGUSR2)!=0)tr.mask_errors++;store(c);}
#define F(name,c) static void name(void){mask(c);}
F(A,'A') F(B,'B') F(C,'C') F(P,'1') F(Q,'2') F(R,'3') F(X,'a') F(Y,'b') F(Z,'c')
static void prep(void){tr.pr++;} static void parent(void){tr.pa++;errno=0;} static void child(void){tr.ch++;errno=0;}
static int once(int raw){
 int f[2],status;CK(pipe(f)==0);memset(&tr,0,sizeof tr);
 pid_t pid=raw?_Fork():fork();CK(pid>=0);if(pid==0){close(f[0]);int ok=write(f[1],&tr,sizeof tr)==sizeof tr;_exit(ok?0:7);}
 close(f[1]);struct obs other;ssize_t n=read(f[0],&other,sizeof other);close(f[0]); CK(n==sizeof other&&waitpid(pid,&status,0)==pid&&status==0);
 CK(!tr.mask_errors&&!other.mask_errors);if(raw){CK(!tr.n&&!other.n&&!tr.pr&&!other.pr);return 0;}
 CK(tr.n==6&&other.n==6&&!memcmp(tr.order,"CBA123",6)&&!memcmp(other.order,"CBAabc",6));
 CK(tr.ch==0&&other.pa==0&&tr.pr==tr.pa&&tr.pr==other.pr&&other.pr==other.ch);
 return 0;
}
static void *worker(void *p){(void)p;for(int i=0;i<8;i++){if(pthread_atfork(prep,parent,child) || once(0))return (void*)1;}return NULL;}
struct ins{unsigned short op;unsigned char t,f;unsigned k;};struct flt{unsigned short n;struct ins *p;};
static int failure(void){
 /* This disposable child cannot create new processes once its own filter is installed. */
 struct ins ins[]={{0x20,0,0,0},{0x15,0,1,SYS_fork},{6,0,0,0x00050000|EAGAIN},{0x15,0,1,SYS_clone},{6,0,0,0x00050000|EAGAIN},{6,0,0,0x7fff0000}};struct flt prog={6,ins};
 CK(syscall(SYS_prctl,38,1,0,0,0)==0&&syscall(SYS_prctl,22,2,&prog,0,0)==0);
 memset(&tr,0,sizeof tr); errno=0;pid_t x=fork();if(!x)_exit(90);int e=errno;
 CK(x==-1&&e==EAGAIN&&tr.pr==tr.pa&&tr.pr>0&&!tr.ch&&!tr.mask_errors&&!memcmp(tr.order,"CBA123",6));return 0;}
int main(void){
 sigset_t s;sigemptyset(&s);sigaddset(&s,SIGUSR1);CK(!sigprocmask(SIG_SETMASK,&s,NULL));
 CK(!pthread_atfork(A,P,X)&&!pthread_atfork(NULL,NULL,NULL)&&!pthread_atfork(B,Q,Y)&&!pthread_atfork(C,R,Z));for(int i=0;i<128;++i)CK(!pthread_atfork(prep,parent,child));
 CK(!once(0)&&!once(1));pthread_t workers[3];for(int i=0;i<3;i++)CK(!pthread_create(workers+i,NULL,worker,NULL));
 for(int i=0;i<4;i++){CK(!once(0));}
 for(int i=0;i<3;i++){void *r=(void*)1;CK(!pthread_join(workers[i],&r)&&!r);}
 pid_t pid=_Fork();CK(pid>=0);if(!pid)_exit(failure());int status;CK(waitpid(pid,&status,0)==pid&&status==0);
 puts("handlers snapshot reverse/forward order; _Fork bypass; 3 workers; private denied fork preserves EAGAIN");return 0;}
