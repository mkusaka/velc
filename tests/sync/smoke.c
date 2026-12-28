#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

_Static_assert(sizeof(pthread_rwlock_t)==56 && _Alignof(pthread_rwlock_t)==8,"rwlock LP64 size");
_Static_assert(sizeof(pthread_rwlockattr_t)==8&&_Alignof(pthread_rwlockattr_t)==4,"attribute");
#define CHECK(expr,id) do { if (!(expr)) return (id); } while(0)
static pthread_rwlock_t one=PTHREAD_RWLOCK_INITIALIZER;
struct shared {
    pthread_rwlock_t lock;
    uint64_t value, inverse;
};
static int worker(struct shared *s, int writer) {
    uint64_t observed=0;
    for(unsigned i=0;i<12000;i++) {
        if(writer) {
            CHECK(!pthread_rwlock_wrlock(&s->lock),40);
            CHECK(s->inverse==~s->value,41);
            s->value++;
            s->inverse=~s->value;
        } else {
            CHECK(!pthread_rwlock_rdlock(&s->lock),42);
            CHECK(s->inverse==~s->value && observed<=s->value,43);
            observed=s->value;
        }
        CHECK(!pthread_rwlock_unlock(&s->lock),44);
    }
    return 0;
}
static int wait_status(int child) {
    int status=-1;
    if(syscall(SYS_wait4,child,&status,0,0)!=child || (status&127))return -1;
    return status>>8;
}
int main(void) {
    pthread_rwlockattr_t a;
    int value=-1;
    errno=124;
    CHECK(!pthread_rwlockattr_init(&a),1);
    CHECK(!pthread_rwlockattr_getpshared(&a,&value)&&value==PTHREAD_PROCESS_PRIVATE,2);
    CHECK(pthread_rwlockattr_setpshared(&a,-1)==EINVAL,3);
    CHECK(pthread_rwlockattr_setpshared(&a,2)==EINVAL,4);
    CHECK(!pthread_rwlock_rdlock(&one) && !pthread_rwlock_tryrdlock(&one),5);
    CHECK(pthread_rwlock_trywrlock(&one)==EBUSY,6);
    CHECK(!pthread_rwlock_unlock(&one)&&pthread_rwlock_trywrlock(&one)==EBUSY,7);
    CHECK(!pthread_rwlock_unlock(&one)&&!pthread_rwlock_trywrlock(&one),8);
    CHECK(!pthread_rwlock_unlock(&one),9);
    struct timespec malformed={.tv_sec=1,.tv_nsec=1000000000L};
    CHECK(!pthread_rwlock_timedrdlock(&one,&malformed),10); /* immediately available */
    CHECK(!pthread_rwlock_unlock(&one)&&!pthread_rwlock_destroy(&one),11);
    CHECK(errno==124,12);
    struct shared *s=mmap(NULL,sizeof(*s),PROT_READ|PROT_WRITE,MAP_SHARED|MAP_ANONYMOUS,-1,0);
    CHECK(s!=MAP_FAILED,13);
    CHECK(!pthread_rwlockattr_setpshared(&a,PTHREAD_PROCESS_SHARED),14);
    CHECK(!pthread_rwlockattr_getpshared(&a,&value)&&value==PTHREAD_PROCESS_SHARED,15);
    CHECK(!pthread_rwlock_init(&s->lock,&a),16);
    CHECK(!pthread_rwlockattr_destroy(&a),17);
    s->value=0;s->inverse=UINT64_MAX;
    CHECK(!pthread_rwlock_wrlock(&s->lock),18);
    int child=(int)syscall(SYS_clone,SIGCHLD,0,0,0,0);
    CHECK(child>=0,19);
    if(!child) {
        struct timespec expired={.tv_sec=0,.tv_nsec=1};
        errno=123;
        if (pthread_rwlock_tryrdlock(&s->lock)!=EBUSY) _exit(50);
        if (pthread_rwlock_trywrlock(&s->lock)!=EBUSY) _exit(51);
        if (pthread_rwlock_timedrdlock(&s->lock,&malformed)!=EINVAL) _exit(52);
        if (pthread_rwlock_timedwrlock(&s->lock,&expired)!=ETIMEDOUT) _exit(53);
        if (pthread_rwlock_timedrdlock(&s->lock,&expired)!=ETIMEDOUT) _exit(54);
        if (errno!=123) _exit(55);
        _exit(0);
    }
    int rc=wait_status(child);
    CHECK(!rc,rc<0?56:rc);
    int children[5];
    for(int k=0;k<5;k++) {
        int pid=(int)syscall(SYS_clone,SIGCHLD,0,0,0,0);
        CHECK(pid>=0,21);
        if(!pid) _exit(worker(s,k%2==0));
        children[k]=pid;
    }
    struct timespec delay={.tv_sec=0,.tv_nsec=1000000};
    nanosleep(&delay,0); /* provide opportunity for actual futex waiters */
    CHECK(!pthread_rwlock_unlock(&s->lock),22);
    for(int k=0;k<5;k++) {
        int r=wait_status(children[k]);
        CHECK(!r,r<0?57:r);
    }
    CHECK(s->value==36000 && s->inverse==~s->value,23);
    CHECK(!pthread_rwlock_destroy(&s->lock),24);
    CHECK(!munmap(s,sizeof(*s)),25);
    CHECK(puts("rwlock: process-shared 36000 writes, 24000 reads")>=0,26);
    return 28;
}
