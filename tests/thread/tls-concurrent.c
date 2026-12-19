#define _GNU_SOURCE
#include <pthread.h>
#include <threads.h>
#include <unistd.h>
#include <stdatomic.h>
#include <stdint.h>
#include <link.h>
#include <dlfcn.h>
#include <string.h>
#include <errno.h>
#include <locale.h>
#include <stdlib.h>
#include <wchar.h>
#define STR2(x) #x
#define STR(x) STR2(x)
#define CHECK(c) do { if (!(c)) { static const char text[]="DSO TLS check failed at " STR(__LINE__) ": " #c "\n"; \
    (void)write(2,text,sizeof text-1); _Exit(75); } } while (0)
enum { N=8, M=2 };
static _Thread_local _Alignas(128) unsigned long local=42;
static _Atomic int ready,go,seen,release;
static void *module[M];
static const char *const paths[M]={"./tls-a.so","./tls-b.so"};
static const unsigned long tags[M]={117,331};
static uintptr_t addresses[N+1][M];
static locale_t unicode;
typedef unsigned long *(*number)(void);
typedef unsigned char *(*bytes)(void);
typedef unsigned (*counter)(void);
typedef struct { uintptr_t first, result; unsigned mask; } Visit;

static int visit(struct dl_phdr_info *p, size_t n, void *arg) {
    Visit *v=arg;
    CHECK(n>=sizeof(*p));
    if (p->dlpi_tls_modid) {
        CHECK(p->dlpi_tls_data!=NULL);
        uintptr_t loc=(uintptr_t)p->dlpi_tls_data;
        int i=(int)p->dlpi_tls_modid-1;
        CHECK(i>=0 && i<=M);
        uintptr_t stamp=i ? addresses[v->first][i-1] : (uintptr_t)&local;
        CHECK(stamp>=loc && stamp-loc<8192);
        CHECK(!(v->mask & (1u<<i)));
        v->mask |= 1u<<i;
    }
    return 0;
}

static void probe(int i) {
    CHECK(local==42);
    local+=i+1;
    for (int k=0;k<M;++k) {
        void *h=dlopen(paths[k], RTLD_NOW|RTLD_NOLOAD);
        CHECK(h && h==module[k]);
        number stamp=(number)dlsym(h,"entry");
        number other=(number)dlsym(h,"other");
        bytes buffer=(bytes)dlsym(h,"buffer");
        counter count=(counter)dlsym(h,"count_init");
        CHECK(stamp && other && buffer && count && count()==1);
        unsigned long *p=dlsym(h,"stamp");
        unsigned char *q=dlsym(h,"area");
        CHECK(p && p==stamp() && !((uintptr_t)p%4096));
        CHECK(q && q==buffer() && !((uintptr_t)q%512));
        CHECK(*p==tags[k]+(i==0?10:0));
        CHECK(*other()==tags[k]*3+(i==0?11:0));
        CHECK(q[0]==0 && q[2047]==0 && q[9190]==(i==0?12:0));
        addresses[i][k]=(uintptr_t)p;
        *p=900+i+k;
        q[9190]=(unsigned char)(i+1);
        CHECK(!dlclose(h));
    }
    Visit v={.first=i};
    CHECK(!dl_iterate_phdr(visit,&v) && v.mask==7);
    CHECK(local==43u+(unsigned)i);
}

static void verify(int i) {
    for(int k=0;k<M;++k) {
        unsigned long *p=dlsym(module[k],"stamp");
        unsigned char *q=dlsym(module[k],"area");
        CHECK((uintptr_t)p==addresses[i][k] && *p==900u+(unsigned)(i+k));
        CHECK(q[9190]==i+1);
    }
}

static void *worker(void *arg) {
    int i=(int)(uintptr_t)arg;
    CHECK(uselocale(NULL)==LC_GLOBAL_LOCALE && MB_CUR_MAX==1);
    if (i&1) CHECK(uselocale(unicode)==LC_GLOBAL_LOCALE);
    atomic_fetch_add(&ready,1);
    while (!atomic_load(&go)) thrd_yield();
    probe(i);
    CHECK(!dlerror());
    const char *symbol=(i&1)?"missingOdd":"missingEven";
    CHECK(!dlsym(module[0],symbol));
    atomic_fetch_add(&seen,1);
    while (!atomic_load(&release)) thrd_yield();
    char *e=dlerror();
    CHECK(e && strstr(e,symbol) && !dlerror());
    CHECK(MB_CUR_MAX==((i&1)?4u:1u));
    mbstate_t state={0}; wchar_t x=0;
    size_t got=mbrtowc(&x,"\xc3\xa9",2,&state);
    CHECK((i&1)?(got==2 && x==0xe9):(got==1 && x==0xdfc3));
    verify(i);
    if (i&1) CHECK(uselocale(LC_GLOBAL_LOCALE)==unicode);
    return arg;
}

int main(int argc,char **argv) {
    (void)argv;
    if (argc>1) {
        CHECK(!dlopen("./tls-initial-exec.so",RTLD_NOW) && dlerror());
        CHECK(!dlopen("./tls-initial-exec.so",RTLD_NOLOAD|RTLD_NOW) && dlerror());
    }
    CHECK(setlocale(LC_ALL,"C"));
    unicode=newlocale(LC_CTYPE_MASK,"C.UTF-8",(locale_t)0);
    CHECK(unicode && MB_CUR_MAX==1);
    pthread_t tasks[N];
    for (int i=0;i<N/2;++i) {
        CHECK(!pthread_create(tasks+i,NULL,worker,(void *)(uintptr_t)(i+1)));
    }
    while (atomic_load(&ready)!=N/2) thrd_yield();
    for (int i=0;i<M;++i) {
        module[i]=dlopen(paths[i],RTLD_NOW|RTLD_LOCAL);
        if (!module[i]) {char *e=dlerror(); if (e) (void)write(2,e,strlen(e));}
        CHECK(module[i] && (i==0 || module[i]!=module[0]));
    }
    for (int i=N/2;i<N;++i) {
        CHECK(!pthread_create(tasks+i,NULL,worker,(void *)(uintptr_t)(i+1)));
    }
    atomic_store(&go,1);
    probe(0);
    while (atomic_load(&seen)!=N) thrd_yield();
    for (int i=0;i<=N;++i) for(int k=0;k<M;++k) {
        CHECK(addresses[i][k] && addresses[i][k]!=addresses[i][k^1]);
        for (int j=0;j<i;++j) CHECK(addresses[j][k]!=addresses[i][k]);
    }
    CHECK(!dlerror() && MB_CUR_MAX==1);
    atomic_store(&release,1);
    for (int i=0;i<N;++i) {
        void *ans;
        CHECK(!pthread_join(tasks[i],&ans) && (uintptr_t)ans==(uintptr_t)(i+1));
    }
    verify(0);
    CHECK(!dlclose(module[0]) && !dlclose(module[1]));
    freelocale(unicode);
    return 51;
}
