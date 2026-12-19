#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stddef.h>
#include <unistd.h>

extern int __velc_cancel_mode_metadata(int,int *);
extern int __velc_cancel_type_metadata(int,int *);
extern int __velc_cancel_test_metadata(void);
struct cells {
    _Atomic unsigned pending;
    _Atomic unsigned char disable;
    _Atomic unsigned char asynchronous;
    unsigned char reserved[6];
};
_Static_assert(sizeof(struct cells)==12&&_Alignof(struct cells)==4,"private layout");
_Static_assert(offsetof(struct cells,disable)==4&&offsetof(struct cells,asynchronous)==5,"private fields");
static struct cells *state(void){
    unsigned char *p;
    __asm__ volatile("mov %%fs:0,%0":"=r"(p)::"memory");
    return (struct cells *)(p+60);
}
static void must_at(int ok,int at){
    if(!ok){
        char why[]="hidden cancel metadata check failed (see exit status)\n";
        (void)write(2,why,sizeof why-1);
        _exit(at%100+100);
    }
}
#define must(x) must_at((x),__LINE__)
static void expect(unsigned pending,unsigned disable,unsigned asynchronous){
    struct cells *s=state();
    must(atomic_load(&s->pending)==pending);
    must(atomic_load(&s->disable)==disable);
    must(atomic_load(&s->asynchronous)==asynchronous);
}
static pthread_barrier_t rendezvous;
static void sync_all(void){
    int r=pthread_barrier_wait(&rendezvous);
    must(r==0||r==PTHREAD_BARRIER_SERIAL_THREAD);
}
struct params { unsigned pending; int mode; };
static void *worker(void *arg){
    const struct params *p=arg;
    expect(0,0,0);
    int old=-7;
    errno=71;
    /* Inject data only into this running fixture thread's own state. */
    atomic_store(&state()->pending,p->pending);
    must(__velc_cancel_mode_metadata(p->mode,&old)==0&&old==0&&errno==71);
    int wants=(p->mode==0&&p->pending!=0);
    must(__velc_cancel_type_metadata(1,&old)==wants&&old==0&&errno==71);
    must(__velc_cancel_test_metadata()==wants);
    expect(p->pending,(unsigned)p->mode,1);
    sync_all();
    expect(p->pending,(unsigned)p->mode,1);
    old=-9;
    must(__velc_cancel_mode_metadata(INT_MAX,&old)==EINVAL&&old==-9&&errno==71);
    must(__velc_cancel_type_metadata(2,&old)==EINVAL&&old==-9&&errno==71);
    expect(p->pending,(unsigned)p->mode,1);
    must(__velc_cancel_type_metadata(0,&old)==0&&old==1);
    expect(p->pending,(unsigned)p->mode,0);
    sync_all();
    expect(p->pending,(unsigned)p->mode,0);
    return arg;
}
int main(void){
    alarm(5);
    expect(0,0,0);
    int old=-6;
    errno=71;
    must(__velc_cancel_mode_metadata(-1,&old)==EINVAL&&old==-6&&errno==71);
    must(__velc_cancel_type_metadata(INT_MIN,&old)==EINVAL&&old==-6&&errno==71);
    expect(0,0,0);
    atomic_store(&state()->pending,1);
    must(__velc_cancel_mode_metadata(1,&old)==0&&old==0);
    must(__velc_cancel_type_metadata(1,NULL)==0);
    expect(1,1,1);
    struct params args[2]={{1,2},{0,0}};
    pthread_t workers[2];
    must(pthread_barrier_init(&rendezvous,NULL,3)==0);
    for(unsigned i=0;i<2;i++)must(pthread_create(&workers[i],NULL,worker,&args[i])==0);
    sync_all();
    expect(1,1,1);
    must(__velc_cancel_test_metadata()==0);
    must(__velc_cancel_mode_metadata(2,&old)==0&&old==1);
    must(__velc_cancel_type_metadata(1,&old)==0&&old==1);
    expect(1,2,1);
    must(__velc_cancel_mode_metadata(0,&old)==0&&old==2);
    must(__velc_cancel_test_metadata()==1);
    must(__velc_cancel_type_metadata(0,&old)==0&&old==1);
    must(__velc_cancel_type_metadata(1,&old)==1&&old==0);
    expect(1,0,1);
    sync_all();
    for(unsigned i=0;i<2;i++){void *ret=0;must(pthread_join(workers[i],&ret)==0&&ret==&args[i]);}
    must(pthread_barrier_destroy(&rendezvous)==0);
    expect(1,0,1);
    static const char ok[]="private self-only cancellation metadata: invalid, masked, async indication and isolation\n";
    must(write(1,ok,sizeof ok-1)==sizeof ok-1);
    return 0;
}
