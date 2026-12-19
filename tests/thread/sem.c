#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

_Static_assert(sizeof(sem_t)==32 && _Alignof(sem_t)==4,"musl LP64 sem_t");
#define C(x,n) do {if(!(x))return n;}while(0)
static sem_t sem;
static sem_t from_handler;
static volatile sig_atomic_t irq;
static _Atomic int armed,finished,counter;
static void signal_handler(int sig) {
    if (sig==SIGUSR2) irq=(sem_post(&from_handler)==0)?2:-1;
}
static void *interrupted_wait(void *arg) {
    (void)arg;
    atomic_store(&armed,1);
    int ret=sem_wait(&sem);
    uintptr_t e=(ret==-1)?(unsigned)errno:0;
    atomic_store(&finished,1);
    return (void *)e;
}
static void *consumer(void *arg) {
    (void)arg;
    for(unsigned i=0;i<2000;++i) {
        if(sem_wait(&sem)) return (void *)(uintptr_t)1;
        atomic_fetch_add_explicit(&counter,1,memory_order_relaxed);
    }
    return 0;
}

int main(void) {
    memset(&sem,0xba,sizeof(sem));
    errno=177;
    C(sem_init(&sem,0,SEM_VALUE_MAX)==0 && errno==177,100);
    for(size_t i=12;i<sizeof(sem);++i) C(((unsigned char *)&sem)[i]==0xba,101);
    C(sem_post(&sem)==-1 && errno==EOVERFLOW,102);
    int value;
    C(sem_getvalue(&sem,&value)==0 && value==SEM_VALUE_MAX,103);
    C(sem_destroy(&sem)==0,104);
    unsigned char snapshot[sizeof(sem)];
    memcpy(snapshot,&sem,sizeof(sem));
    C(sem_init(&sem,0,(unsigned)SEM_VALUE_MAX+1u)==-1 && errno==EINVAL &&
      !memcmp(snapshot,&sem,sizeof(sem)),105);
    C(sem_init(&sem,0,1)==0,106);
    struct timespec impossible={-1,-1},past={1,0};
    C(sem_timedwait(&sem,&impossible)==0 && sem_trywait(&sem)==-1 && errno==EAGAIN,107);
    C(sem_timedwait(&sem,&impossible)==-1 && errno==EINVAL,108);
    C(sem_timedwait(&sem,&past)==-1 && errno==ETIMEDOUT,109);
    struct timespec deadline;
    C(clock_gettime(CLOCK_REALTIME,&deadline)==0,110);
    deadline.tv_nsec+=30000000;
    if(deadline.tv_nsec>=1000000000){deadline.tv_sec++;deadline.tv_nsec-=1000000000;}
    C(sem_timedwait(&sem,&deadline)==-1 && errno==ETIMEDOUT,111);
    C(sem_init(&from_handler,0,0)==0,112);
    struct sigaction sa={.sa_handler=signal_handler};
    C(sigemptyset(&sa.sa_mask)==0 && sigaction(SIGUSR1,&sa,0)==0 && sigaction(SIGUSR2,&sa,0)==0,113);
    C(raise(SIGUSR2)==0 && irq==2 && sem_trywait(&from_handler)==0,114);
    pthread_t t[8];
    C(pthread_create(&t[0],0,interrupted_wait,0)==0,115);
    const struct timespec pause={0,1000000};
    for(int i=0;i<300 && !atomic_load(&finished);++i) {
        nanosleep(&pause,0);
        if(atomic_load(&armed) && !atomic_load(&finished)){
            int r=pthread_kill(t[0],SIGUSR1);
            C(r==0 || r==ESRCH,116);
        }
    }
    void *res=0;
    C(atomic_load(&finished) && pthread_join(t[0],&res)==0 && (uintptr_t)res==EINTR,117);
    for(int i=0;i<8;++i) C(pthread_create(&t[i],0,consumer,0)==0,118);
    for(int i=0;i<16000;++i) C(sem_post(&sem)==0,119);
    for(int i=0;i<8;++i) {res=(void *)(uintptr_t)1;C(pthread_join(t[i],&res)==0 && !res,120);}
    C(atomic_load(&counter)==16000 && sem_getvalue(&sem,&value)==0 && value==0 && sem_destroy(&sem)==0,121);
    // All velc threads have joined before fork; use only a disposable shared mapping.
    sem_t *share=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_ANONYMOUS|MAP_SHARED,-1,0);
    C(share!=MAP_FAILED && sem_init(share,1,0)==0,122);
    int fd[2];
    C(pipe(fd)==0,123);
    pid_t p=fork();
    C(p>=0,124);
    if(!p) {
        close(fd[0]);
        if(write(fd[1],"x",1)!=1) _exit(125);
        _exit(sem_wait(share)==0?46:126);
    }
    close(fd[1]);
    char ready=0;C(read(fd[0],&ready,1)==1 && ready=='x',127);
    for (int i=0;i<300 && __atomic_load_n(&share->__val[0],__ATOMIC_ACQUIRE)>=0;++i) nanosleep(&pause,0);
    C(__atomic_load_n(&share->__val[0],__ATOMIC_ACQUIRE)<0,131);
    C(sem_post(share)==0,128);
    int status=0;
    C(waitpid(p,&status,0)==p && WIFEXITED(status) && WEXITSTATUS(status)==46,129);
    C(sem_getvalue(share,&value)==0 && value==0 && sem_destroy(share)==0 && munmap(share,4096)==0,130);
    close(fd[0]);
    return 46;
}
