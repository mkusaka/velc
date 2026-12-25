#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <stddef.h>
#include <sys/wait.h>
#include <unistd.h>

struct cells {
    _Atomic unsigned pending;
    _Atomic unsigned char disable;
    _Atomic unsigned char asynchronous;
    unsigned char reserved[6];
};
_Static_assert(sizeof(struct cells)==12&&_Alignof(struct cells)==4,"private layout");
_Static_assert(offsetof(struct cells,disable)==4&&offsetof(struct cells,asynchronous)==5,"private fields");
static unsigned char *tp(void){
    unsigned char *p;
    __asm__ volatile("mov %%fs:0,%0":"=r"(p)::"memory");
    return p;
}
static struct cells *state(void){return (struct cells *)(tp()+60);}
static _Atomic int *signal_lock(void){return (_Atomic int *)(tp()+176);}
static void must(int ok,int code){if(!ok)_exit(code);}
static void matches(unsigned p,unsigned d,unsigned a,int code){
    struct cells*s=state();
    must(atomic_load(&s->pending)==p&&atomic_load(&s->disable)==d&&
        atomic_load(&s->asynchronous)==a,code);
}
static void seed(void){
    struct cells*s=state();
    /* Synthetic own-thread state. This fixture does not implement or invoke
       cancellation, and no other thread reads the test-written fields. */
    atomic_store(&s->pending,1);
    atomic_store(&s->disable,2);
    atomic_store(&s->asynchronous,1);
}
static pthread_key_t key;
static int cleanup_seen, destructor_seen;
static void cleanup(void *arg){
    (void)arg;
    matches(1,1,0,82);
    ++cleanup_seen;
}
static void destructor(void *arg){
    (void)arg;
    matches(1,1,0,83);
    must(cleanup_seen==1,84);
    ++destructor_seen;
}
static void *worker(void *arg){
    matches(0,0,0,81);
    seed();
    must(pthread_setspecific(key,arg)==0,85);
    pthread_cleanup_push(cleanup,arg);
    pthread_exit(arg);
    pthread_cleanup_pop(0);
    return 0;
}
int main(void){
    alarm(5);
    matches(0,0,0,70);
    seed();
    must(pthread_key_create(&key,destructor)==0,71);
    pthread_t t;
    int arg;
    must(pthread_create(&t,0,worker,&arg)==0,72);
    void *returned=0;
    must(pthread_join(t,&returned)==0&&returned==&arg,73);
    must(cleanup_seen==1&&destructor_seen==1,74);
    matches(1,2,1,75);
    must(pthread_key_delete(key)==0,76);
    /* Artificial administrative owner bit on this own TCB. The fork
       child must not inherit a lock owner; the parent's copy is unchanged. */
    atomic_store(signal_lock(),1);
    pid_t kid=fork();
    must(kid>=0,77);
    if(!kid){
        matches(1,2,1,78);
        must(atomic_load(signal_lock())==0,79);
        _exit(0);
    }
    must(atomic_load(signal_lock())==1,80);
    atomic_store(signal_lock(),0);
    /* `waitpid` acts on a pending request, so take the synthetic one back. */
    atomic_store(&state()->pending,0);
    int status=0;
    must(waitpid(kid,&status,0)==kid&&WIFEXITED(status)&&WEXITSTATUS(status)==0,86);
    static const char ok[]="private cancellation TCB state: initial, clone, fork, exit and TSD\n";
    must(write(1,ok,sizeof ok-1)==sizeof ok-1,87);
    return 0;
}
