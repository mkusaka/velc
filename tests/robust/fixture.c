#define _GNU_SOURCE
#include <pthread.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

#define C(x) do { if(!(x)){fprintf(stderr,"robust %s:%d errno %d\n",__func__,__LINE__,errno);return 1;} } while(0)
struct share{pthread_mutex_t held[4];int published;};
struct waitarg{pthread_mutex_t *m; int fd,first,consistent,release;};
static void *recover_waiter(void *vp) {
 struct waitarg *a=vp;char x='w';if(write(a->fd,&x,1)!=1)return (void*)1;
 a->first=pthread_mutex_lock(a->m);
 if(a->first==EOWNERDEAD) a->consistent=pthread_mutex_consistent(a->m);
 if(a->first==EOWNERDEAD || !a->first) a->release=pthread_mutex_unlock(a->m);
 return 0;
}
static int child(struct share *s,int ready,int gate,int pass) {
 char b;
 if(pass==2) {C(pthread_mutex_lock(&s->held[2])==EOWNERDEAD);s->published++;return 0;}
 for(int i=0;i<4;i++)C(!pthread_mutex_lock(&s->held[i]));
 // remove an interior node, reinsert it, then release another interior node.
 C(!pthread_mutex_unlock(&s->held[1])); C(!pthread_mutex_lock(&s->held[1]));
 C(!pthread_mutex_unlock(&s->held[3]));
 C(!pthread_mutex_lock(&s->held[0])); // abandoned recursive depth is reset
 C(pthread_mutex_consistent(&s->held[0])==EINVAL);
 s->published=345;
 C(write(ready,"x",1)==1);C(read(gate,&b,1)==1);return 0;
}
static int start(const char *other,int fd,int ready,int gate,int pass,pid_t *pid) {
 char f[24],r[24],g[24],p[24];snprintf(f,sizeof f,"%d",fd);snprintf(r,sizeof r,"%d",ready);
 snprintf(g,sizeof g,"%d",gate);snprintf(p,sizeof p,"%d",pass);
 *pid=fork();C(*pid>=0);if(!*pid){execl(other,other,"child",f,r,g,p,(char*)0);_Exit(88);}return 0;
}
static int join_child(pid_t pid){int st;C(waitpid(pid,&st,0)==pid && WIFEXITED(st)&&WEXITSTATUS(st)==0);return 0;}
static int process(const char *other){
 int fd=memfd_create("velc-owned-robust",0),a[2],b[2],w[2];C(fd>=0 && !ftruncate(fd,4096));
 struct share*s=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);C(s!=MAP_FAILED);
 pthread_mutexattr_t at;C(!pthread_mutexattr_init(&at));C(!pthread_mutexattr_setrobust(&at,PTHREAD_MUTEX_ROBUST));C(!pthread_mutexattr_setpshared(&at,PTHREAD_PROCESS_SHARED));
 for(int i=0;i<4;i++){C(!pthread_mutexattr_settype(&at,i==0?PTHREAD_MUTEX_RECURSIVE:i==1?PTHREAD_MUTEX_ERRORCHECK:PTHREAD_MUTEX_NORMAL));C(!pthread_mutex_init(&s->held[i],&at));}C(!pthread_mutexattr_destroy(&at));
 C(!pipe(a)&&!pipe(b)&&!pipe(w));pid_t pid;C(!start(other,fd,a[1],b[0],1,&pid));
 char x;C(read(a[0],&x,1)==1);C(s->published==345);C(pthread_mutex_trylock(&s->held[1])==EBUSY);
 struct waitarg wa={&s->held[0],w[1],-1,-1,-1};pthread_t t;C(!pthread_create(&t,0,recover_waiter,&wa));
 C(read(w[0],&x,1)==1);C(write(b[1],"g",1)==1);void *result=(void*)1;
 C(!pthread_join(t,&result)&&!result);C(wa.first==EOWNERDEAD && wa.consistent==0 && wa.release==0);
 C(!join_child(pid));
 C(!pthread_mutex_lock(&s->held[0])&&!pthread_mutex_unlock(&s->held[0]));
 C(pthread_mutex_lock(&s->held[1])==EOWNERDEAD);C(pthread_mutex_trylock(&s->held[1])==EBUSY);
 // Deliberately release without consistent: this mutex must remain unusable.
 C(!pthread_mutex_unlock(&s->held[1]));C(pthread_mutex_lock(&s->held[1])==ENOTRECOVERABLE);
 C(!start(other,fd,a[1],b[0],2,&pid)&&!join_child(pid));C(s->published==346);
 C(pthread_mutex_trylock(&s->held[2])==EOWNERDEAD);C(!pthread_mutex_consistent(&s->held[2]));C(!pthread_mutex_unlock(&s->held[2]));
 C(!pthread_mutex_trylock(&s->held[3])&&!pthread_mutex_unlock(&s->held[3]));
 for(int i=0;i<4;i++)C(!pthread_mutex_destroy(&s->held[i]));
 C(!munmap(s,4096)&&!close(fd));C(!close(a[0])&&!close(a[1])&&!close(b[0])&&!close(b[1])&&!close(w[0])&&!close(w[1]));return 0;
}
struct abandon{pthread_mutex_t *m;int f;};
static void *leave(void *v){struct abandon*a=v;if(pthread_mutex_lock(a->m)||write(a->f,"l",1)!=1)return (void*)1;return 0;}
static void *check_inconsistent(void *p){return (void*)(intptr_t)pthread_mutex_consistent(p);}
static void *child_observer(void *vp){
 struct share*s=vp;if(pthread_mutex_lock(&s->held[1])!=EOWNERDEAD)_Exit(91);
 if(pthread_mutex_consistent(&s->held[1])||pthread_mutex_unlock(&s->held[1]))_Exit(92);
 if(pthread_mutex_trylock(&s->held[0])!=EBUSY)_Exit(93);
 _Exit(0);
}
static int child_reset(void){
 int fd=memfd_create("velc-owned-fork-reset",0);C(fd>=0&&!ftruncate(fd,4096));struct share*s=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);C(s!=MAP_FAILED&&!close(fd));
 pthread_mutexattr_t a;C(!pthread_mutexattr_init(&a)&&!pthread_mutexattr_setrobust(&a,PTHREAD_MUTEX_ROBUST)&&!pthread_mutexattr_setpshared(&a,PTHREAD_PROCESS_SHARED));
 C(!pthread_mutex_init(&s->held[0],&a)&&!pthread_mutex_init(&s->held[1],&a)&&!pthread_mutexattr_destroy(&a));C(!pthread_mutex_lock(&s->held[0]));pid_t p=fork();C(p>=0);
 if(!p){pthread_t t;C(!pthread_mutex_lock(&s->held[1]));C(!pthread_create(&t,0,child_observer,s));pthread_exit(0);}
 C(!join_child(p));C(!pthread_mutex_unlock(&s->held[0]));C(!pthread_mutex_destroy(&s->held[0])&&!pthread_mutex_destroy(&s->held[1])&&!munmap(s,4096));return 0;
}
static int thread_death(int detached){
 pthread_mutexattr_t ma;pthread_attr_t at;pthread_mutex_t m;
 C(!pthread_mutexattr_init(&ma)&&!pthread_mutexattr_setrobust(&ma,PTHREAD_MUTEX_ROBUST)&&!pthread_mutex_init(&m,&ma)&&!pthread_mutexattr_destroy(&ma));
 C(!pthread_attr_init(&at));if(detached)C(!pthread_attr_setdetachstate(&at,PTHREAD_CREATE_DETACHED));
 int p[2];C(!pipe(p));struct abandon a={&m,p[1]};pthread_t t;C(!pthread_create(&t,&at,leave,&a));char x;C(read(p[0],&x,1)==1);if(!detached){void*r;C(!pthread_join(t,&r)&&!r);}
 C(pthread_mutex_lock(&m)==EOWNERDEAD);
 pthread_t other;void*rc;C(!pthread_create(&other,0,check_inconsistent,&m)&&!pthread_join(other,&rc)&&(intptr_t)rc==EPERM);
 errno=191;C(!pthread_mutex_consistent(&m)&&errno==191);C(pthread_mutex_consistent(&m)==EINVAL);C(!pthread_mutex_unlock(&m));C(!pthread_mutex_destroy(&m));C(!close(p[0])&&!close(p[1])&&!pthread_attr_destroy(&at));return 0;
}
/* Fault gate, restricted to the disposable test process. */
static int deny_registration(void) {
    typedef struct {uint16_t op;uint8_t jt,jf;uint32_t k;} insn;
    struct {unsigned short n;const insn *code;} prog;
    static const insn code[]={
       {0x20,0,0,0}, {0x15,0,1,273}, {0x06,0,0,0x00050001}, {0x06,0,0,0x7fff0000}
    };
    prog.n=sizeof code/sizeof *code;prog.code=code;
    long r;
    register long a4 __asm__("r10")=0,a5 __asm__("r8")=0,a6 __asm__("r9")=0;
    __asm__ volatile("syscall":"=a"(r):"a"(157L),"D"(38L),"S"(1L),"d"(0L),
                     "r"(a4),"r"(a5),"r"(a6):"rcx","r11","memory");
    if(r)return -1;
    __asm__ volatile("syscall":"=a"(r):"a"(317L),"D"(1L),"S"(0L),"d"(&prog):"rcx","r11","memory");
    return r!=0;
}
static int registration_failure(void) {
 pthread_mutexattr_t a;pthread_mutex_t m,normal=PTHREAD_MUTEX_INITIALIZER;
 C(!pthread_mutexattr_init(&a)&&!pthread_mutexattr_setrobust(&a,PTHREAD_MUTEX_ROBUST)&&!pthread_mutex_init(&m,&a)&&!pthread_mutexattr_destroy(&a));
 C(!deny_registration());
 /* As in musl, the mutex works; only the kernel does not know the list. */
 errno=123;C(!pthread_mutex_trylock(&m) && errno==123 && pthread_mutex_trylock(&m)==EBUSY && !pthread_mutex_unlock(&m));
 C(!pthread_mutex_lock(&m) && errno==123 && !pthread_mutex_unlock(&m));
 C(!pthread_mutex_lock(&normal)&&!pthread_mutex_unlock(&normal)&&!pthread_mutex_destroy(&normal)&&!pthread_mutex_destroy(&m));return 0;
}
int main(int n,char**v){
 if(n==6&&!strcmp(v[1],"child")){struct share*s=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,atoi(v[2]),0);C(s!=MAP_FAILED);int r=child(s,atoi(v[3]),atoi(v[4]),atoi(v[5]));_Exit(r);}
 if(n==2&&!strcmp(v[1],"--deny-registration"))return registration_failure();
 if(n==2&&!strcmp(v[1],"--fork-reset"))return child_reset();
 C(n==2);C(!process(v[1]));C(!thread_death(0)&&!thread_death(1));puts("robust: real kernel process death, second-owner death, recovery or permanent failure, joined/detached thread exits");return 0;
}
