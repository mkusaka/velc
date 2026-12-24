#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <sched.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>

extern uint64_t transport_ticket(void);
extern int transport_post(pthread_t,uint64_t);
extern int transport_retired(uint64_t);
#define CHECK(p) do { if (!(p)) { fprintf(stderr,"cancel check %d\n",__LINE__); _Exit(90); } } while(0)
struct job { atomic_uint_fast64_t ticket; atomic_int ready, posted, phase, cleanups, destructors; };
static pthread_key_t key;

static void state_smoke(void)
{
    int v=173;
    errno=ERANGE;
    CHECK(pthread_setcancelstate(-1,&v)==EINVAL&&v==173&&errno==ERANGE);
    CHECK(pthread_setcancelstate(3,&v)==EINVAL&&v==173&&errno==ERANGE);
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_MASKED,&v)==0&&v==PTHREAD_CANCEL_ENABLE&&errno==ERANGE);
    pthread_testcancel();
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_DISABLE,&v)==0&&v==PTHREAD_CANCEL_MASKED&&errno==ERANGE);
    pthread_testcancel();
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_ENABLE,NULL)==0&&errno==ERANGE);
    pthread_testcancel();
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_ENABLE,&v)==0&&v==PTHREAD_CANCEL_ENABLE&&errno==ERANGE);
}
static void cleanup(void *raw)
{
    struct job *j=raw;
    int prev=-1;
    CHECK(atomic_load(&j->phase)==3);
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_DISABLE,&prev)==0&&prev==PTHREAD_CANCEL_DISABLE);
    pthread_testcancel(); /* Disabled teardown cannot recursively exit. */
    CHECK(atomic_fetch_add(&j->cleanups,1)==0);
}
static void destructor(void *raw)
{
    struct job *j=raw;
    CHECK(atomic_load(&j->cleanups)==1&&pthread_getspecific(key)==NULL);
    CHECK(atomic_fetch_add(&j->destructors,1)==0);
}
static void *normal_worker(void *raw)
{
    state_smoke();
    return raw;
}
static void *cancel_worker(void *raw)
{
    struct job *j=raw;
    int prev=-1;
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_DISABLE,&prev)==0&&prev==PTHREAD_CANCEL_ENABLE);
    CHECK(pthread_setspecific(key,j)==0);
    pthread_cleanup_push(cleanup,j);
    uint64_t ticket=transport_ticket();
    CHECK(ticket);
    atomic_store(&j->ticket,ticket);
    atomic_store(&j->ready,1);
    while(!atomic_load(&j->posted))sched_yield();
    pthread_testcancel();
    atomic_store(&j->phase,1);
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_MASKED,&prev)==0&&prev==PTHREAD_CANCEL_DISABLE);
    pthread_testcancel();
    atomic_store(&j->phase,2);
    errno=ERANGE; prev=123;
    CHECK(pthread_setcancelstate(3,&prev)==EINVAL&&prev==123&&errno==ERANGE);
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_ENABLE,&prev)==0&&prev==PTHREAD_CANCEL_MASKED);
    atomic_store(&j->phase,3); /* Reached only if enabling itself did not deliver. */
    pthread_testcancel();
    CHECK(0);
    pthread_cleanup_pop(0);
    return NULL;
}
int main(int argc,char **argv)
{
    state_smoke();
    pthread_t t;
    void *out=NULL;
    char normal;
    CHECK(pthread_create(&t,NULL,normal_worker,&normal)==0);
    CHECK(pthread_join(t,&out)==0&&out==&normal);
    puts("cooperative cancel modes: starts enabled, invalid no change, masked, optional old");
    if(argc==2&&!strcmp(argv[1],"no-request"))return 0;
    CHECK(argc==1&&pthread_key_create(&key,destructor)==0);
    struct job j={0};
    CHECK(pthread_create(&t,NULL,cancel_worker,&j)==0);
    while(!atomic_load(&j.ready))sched_yield();
    const uint64_t ticket=atomic_load(&j.ticket);
    CHECK(ticket&&transport_post(t,ticket)==0);
    atomic_store(&j.posted,1);
    CHECK(pthread_join(t,&out)==0&&out==PTHREAD_CANCELED);
    CHECK(atomic_load(&j.phase)==3&&atomic_load(&j.cleanups)==1&&atomic_load(&j.destructors)==1);
    CHECK(transport_retired(ticket)==0&&pthread_key_delete(key)==0);
    puts("explicit checkpoint only: enabled after pending, cleanup then TSD, canceled join");
    return 0;
}
