#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
#include <unistd.h>

extern void __velc_cancel_checkpoint(void);
extern int __velc_cancel_post_self(void);
extern int __velc_cancel_mode_metadata(int, int *);
extern int __velc_cancel_type_metadata(int, int *);
static pthread_key_t key;
struct log {
    unsigned length;
    unsigned events[8];
};
struct cleanup {struct log *log;unsigned tag;};

static _Atomic unsigned *own_pending(void)
{
    unsigned char *p;
    __asm__ volatile("mov %%fs:0,%0":"=r"(p)::"memory");
    return (_Atomic unsigned *)(p+60);
}
static void must_at(int good,int at)
{
    if(!good){
        const char note[]="cooperative checkpoint assertion (see exit status)\n";
        (void)write(2,note,sizeof note-1);
        _exit(at%100+100);
    }
}
#define must(x) must_at(!!(x),__LINE__)
static void add(struct log *l,unsigned n)
{
    must(l->length<sizeof l->events/sizeof *l->events);
    l->events[l->length++]=n;
}
static void teardown_state(void)
{
    int old=-1;
    must(__velc_cancel_mode_metadata(1,&old)==0&&old==1);
    must(__velc_cancel_type_metadata(0,&old)==0&&old==0);
    must(atomic_load(own_pending())==1);
    /* Pinned exit is already disabled. A checkpoint inside cleanup must
       return, not begin a second exit or run remaining handlers early. */
    __velc_cancel_checkpoint();
}
static void on_cleanup(void *arg)
{
    struct cleanup *c=arg;
    teardown_state();
    add(c->log,c->tag);
}
static void on_tsd(void *arg)
{
    struct log *l=arg;
    teardown_state();
    must(l->length==3);
    add(l,4);
}
static void *cancelled(void *arg)
{
    struct log *l=arg;
    struct cleanup a={l,1},b={l,2},c={l,3};
    int old=-1;
    __velc_cancel_checkpoint(); /* initially enabled, no request */
    must(l->length==0);
    must(pthread_setspecific(key,l)==0);
    pthread_cleanup_push(on_cleanup,&a);
    pthread_cleanup_push(on_cleanup,&b);
    pthread_cleanup_push(on_cleanup,&c);
    must(__velc_cancel_mode_metadata(1,&old)==0&&old==0);
    must(__velc_cancel_type_metadata(1,&old)==0&&old==0);
    /* Real hidden self-only posting, not a synthetic store into the TCB.
       The current thread must stay live even with asynchronous metadata. */
    must(__velc_cancel_post_self()==1);
    must(__velc_cancel_post_self()==0);
    __velc_cancel_checkpoint();
    must(atomic_load(own_pending())==1&&l->length==0);
    must(__velc_cancel_mode_metadata(2,&old)==0&&old==1);
    must(__velc_cancel_type_metadata(1,&old)==0&&old==1);
    must(__velc_cancel_post_self()==0);
    __velc_cancel_checkpoint(); /* masked, even when type metadata is async */
    must(atomic_load(own_pending())==1&&l->length==0);
    must(__velc_cancel_mode_metadata(0,&old)==0&&old==2);
    must(l->length==0); /* mode setter does not deliver */
    must(__velc_cancel_type_metadata(0,&old)==0&&old==1);
    __velc_cancel_checkpoint(); /* enabled, deferred, pending: real exit */
    _exit(90);
    pthread_cleanup_pop(0);
    pthread_cleanup_pop(0);
    pthread_cleanup_pop(0);
    return 0;
}
static void *ordinary(void *arg)
{
    must(atomic_load(own_pending())==0);
    __velc_cancel_checkpoint();
    must(__velc_cancel_type_metadata(1,0)==0);
    must(__velc_cancel_post_self()==1); /* even enabled + async does not deliver */
    must(__velc_cancel_post_self()==0);
    must(atomic_load(own_pending())==1);
    must(__velc_cancel_mode_metadata(2,0)==0);
    __velc_cancel_checkpoint();
    must(atomic_load(own_pending())==1);
    return arg;
}
int main(void)
{
    alarm(5);
    pthread_t a,b;
    struct log t={0,{0}};
    void *ra=0,*rb=0;
    must(pthread_key_create(&key,on_tsd)==0);
    must(pthread_create(&a,0,cancelled,&t)==0);
    must(pthread_create(&b,0,ordinary,&t)==0);
    must(pthread_join(a,&ra)==0&&ra==(void *)(uintptr_t)UINTPTR_MAX);
    must(pthread_join(b,&rb)==0&&rb==&t);
    must(t.length==4&&t.events[0]==3&&t.events[1]==2&&t.events[2]==1&&t.events[3]==4);
    must(pthread_key_delete(key)==0);
    must(atomic_load(own_pending())==0);
    static const char ok[]="private self posting/checkpoint: first/duplicate, disabled/masked retention, join sentinel, LIFO and TSD\n";
    must(write(1,ok,sizeof ok-1)==sizeof ok-1);
    return 0;
}
