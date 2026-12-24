#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <semaphore.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

extern uint64_t transport_ticket(void);
extern int transport_post(pthread_t,uint64_t);
extern int transport_retired(uint64_t);
#define CHECK(a) do { if (!(a)) {fprintf(stderr,"entry-check:%d\n",__LINE__);_Exit(91);} } while (0)
// All objects are initialized and live until this case's join. "shared"
// selects the process-shared algorithm; it does not claim cross-process tests.
enum state { NO_REQUEST, PENDING_ENABLED, PENDING_DISABLED, PENDING_MASKED };
enum op { COND_WAIT, COND_PAST, COND_BAD_LOW, COND_BAD_HIGH,
          SEM_WAIT, SEM_PAST, SEM_BAD_LOW, SEM_BAD_HIGH, SEM_TRY };
struct job {
    enum op op; enum state state;
    int shared, tokens, cancel, result, err, clean, destructor, returned;
    atomic_int ready, go;
    uint64_t ticket;
    pthread_cond_t cond;
    pthread_mutex_t mutex;
    sem_t sem;
    pthread_key_t key;
};
static int is_cond(enum op x) {return x<=COND_BAD_HIGH;}
static void cleanup(void *arg) {
    struct job *j=arg;
    CHECK(!j->returned && !j->clean && !j->destructor);
    if (is_cond(j->op)) CHECK(pthread_mutex_unlock(&j->mutex)==0); // ERRORCHECK: proves ownership.
    j->clean=1;
}
static void destroy_value(void *arg) {
    struct job *j=arg;
    CHECK(!j->destructor && j->clean==j->cancel);
    j->destructor=1;
}
static void *entry(void *arg) {
    struct job *j=arg; int old=-1;
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_DISABLE,&old)==0 && old==PTHREAD_CANCEL_ENABLE);
    CHECK(pthread_setspecific(j->key,j)==0);
    if (is_cond(j->op)) CHECK(pthread_mutex_lock(&j->mutex)==0);
    pthread_cleanup_push(cleanup,j);
    if (j->state!=NO_REQUEST) {j->ticket=transport_ticket(); CHECK(j->ticket);}
    atomic_store(&j->ready,1);
    while(!atomic_load(&j->go)) sched_yield();
    int state=j->state==PENDING_DISABLED ? PTHREAD_CANCEL_DISABLE :
              j->state==PENDING_MASKED ? PTHREAD_CANCEL_MASKED : PTHREAD_CANCEL_ENABLE;
    CHECK(pthread_setcancelstate(state,&old)==0 && old==PTHREAD_CANCEL_DISABLE);
    struct timespec ts={.tv_sec=0,.tv_nsec=0};
    if (j->op==COND_BAD_LOW || j->op==SEM_BAD_LOW) ts.tv_nsec=-1;
    if (j->op==COND_BAD_HIGH || j->op==SEM_BAD_HIGH) ts.tv_nsec=1000000000;
    errno=ERANGE;
    switch(j->op) {
    case COND_WAIT: j->result=pthread_cond_wait(&j->cond,&j->mutex);break;
    case COND_PAST: case COND_BAD_LOW: case COND_BAD_HIGH:
        j->result=pthread_cond_timedwait(&j->cond,&j->mutex,&ts);break;
    case SEM_WAIT: j->result=sem_wait(&j->sem);break;
    case SEM_PAST: case SEM_BAD_LOW: case SEM_BAD_HIGH:
        j->result=sem_timedwait(&j->sem,&ts);break;
    case SEM_TRY: j->result=sem_trywait(&j->sem);break;
    }
    j->err=errno; j->returned=1;
    CHECK(pthread_setcancelstate(PTHREAD_CANCEL_DISABLE,NULL)==0);
    pthread_cleanup_pop(0);
    if (is_cond(j->op)) CHECK(pthread_mutex_unlock(&j->mutex)==0);
    return j;
}
static void run(enum op op,enum state state,int shared,int tokens) {
    struct job j={.op=op,.state=state,.shared=shared,.tokens=tokens,.result=-713};
    pthread_mutexattr_t ma;pthread_condattr_t ca;
    CHECK(pthread_mutexattr_init(&ma)==0 && pthread_mutexattr_settype(&ma,PTHREAD_MUTEX_ERRORCHECK)==0);
    CHECK(pthread_mutexattr_setpshared(&ma,shared)==0 && pthread_mutex_init(&j.mutex,&ma)==0);
    CHECK(pthread_mutexattr_destroy(&ma)==0 && pthread_condattr_init(&ca)==0);
    CHECK(pthread_condattr_setpshared(&ca,shared)==0 && pthread_cond_init(&j.cond,&ca)==0);
    CHECK(pthread_condattr_destroy(&ca)==0 && sem_init(&j.sem,shared,(unsigned)tokens)==0);
    CHECK(pthread_key_create(&j.key,destroy_value)==0);
    j.cancel=(state==PENDING_ENABLED && op!=COND_BAD_LOW && op!=COND_BAD_HIGH && op!=SEM_TRY);
    pthread_t thread;void *out=NULL;
    CHECK(pthread_create(&thread,NULL,entry,&j)==0);
    while (!atomic_load(&j.ready)) sched_yield();
    if (is_cond(op)) CHECK(pthread_mutex_trylock(&j.mutex)==EBUSY);
    if (state!=NO_REQUEST) CHECK(transport_post(thread,j.ticket)==0);
    atomic_store(&j.go,1);
    if (op==COND_WAIT && !j.cancel) {
        CHECK(pthread_mutex_lock(&j.mutex)==0);
        CHECK(pthread_cond_signal(&j.cond)==0);
        CHECK(pthread_mutex_unlock(&j.mutex)==0);
    }
    if (op==SEM_WAIT && !tokens && !j.cancel) CHECK(sem_post(&j.sem)==0);
    CHECK(pthread_join(thread,&out)==0);
    CHECK(j.clean==j.cancel && j.destructor && j.returned==!j.cancel);
    CHECK(out==(j.cancel?PTHREAD_CANCELED:(void *)&j));
    if (state!=NO_REQUEST) CHECK(transport_retired(j.ticket)==0);
    if (!j.cancel) {
        if (is_cond(op)) {
            int expect=op==COND_WAIT?0:op==COND_PAST?ETIMEDOUT:EINVAL;
            CHECK(j.result==expect && j.err==ERANGE);
        } else if (tokens || op==SEM_WAIT) {
            // errno is unspecified after successful sem_wait: it can retain
            // EAGAIN from an internal failed try when the posting thread races.
            CHECK(j.result==0);
        } else {
            int e=op==SEM_TRY?EAGAIN:op==SEM_PAST?ETIMEDOUT:EINVAL;
            CHECK(j.result==-1 && j.err==e);
        }
    }
    int count=-1; CHECK(sem_getvalue(&j.sem,&count)==0);
    CHECK(count==((is_cond(op)||j.cancel)?tokens:tokens?tokens-1:0));
    CHECK(pthread_mutex_trylock(&j.mutex)==0 && pthread_mutex_unlock(&j.mutex)==0);
    CHECK(pthread_key_delete(j.key)==0 && pthread_cond_destroy(&j.cond)==0);
    CHECK(sem_destroy(&j.sem)==0 && pthread_mutex_destroy(&j.mutex)==0);
    printf("op=%d state=%d shared=%d initial=%d cancel=%d ret=%d count=%d cleaned=%d destructed=%d\n",
           op,state,shared,tokens,j.cancel,j.result,count,j.clean,j.destructor);
}
int main(int argc,char **argv) {
    if (argc==2 && !strcmp(argv[1],"cond-witness")) {run(COND_PAST,PENDING_ENABLED,0,1);return 0;}
    if (argc==2 && !strcmp(argv[1],"sem-witness")) {run(SEM_WAIT,PENDING_ENABLED,0,1);return 0;}
    int neutral=argc==2 && !strcmp(argv[1],"no-request");
    CHECK(argc==1||neutral);
    for (int s=0;s<2;s++) for (int mode=0;mode<=(neutral?NO_REQUEST:PENDING_MASKED);mode++) {
        for (int op=COND_WAIT;op<=SEM_TRY;op++) {
            if (is_cond(op)) {
                // MASKED while actually waiting is not this entry property.
                if (mode!=PENDING_MASKED || op==COND_BAD_LOW || op==COND_BAD_HIGH) run(op,mode,s,1);
            } else for (int n=0;n<=1;n++) {
                if (mode!=PENDING_MASKED || n || op==SEM_TRY) run(op,mode,s,n);
            }
        }
    }
    return 0;
}
