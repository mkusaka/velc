#define _GNU_SOURCE
#include <link.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
extern int *supplied(unsigned), *imported(unsigned);
extern int consumer_ready(void),check_pair(int,int);
static pthread_barrier_t all;
#ifdef MAIN_TLS
static _Thread_local volatile int own=99;
#define BASE 2
#else
#define BASE 1
#endif
struct trial {int stamp; int main_thread; uintptr_t a,b;};
static void *run(void *p){
    struct trial *t=p;
#ifdef MAIN_TLS
    if(own!=99)abort();
    own=t->stamp;
#endif
    if(check_pair(t->main_thread,t->stamp))abort();
    t->a=(uintptr_t)imported(0);
    t->b=(uintptr_t)imported(1);
    pthread_barrier_wait(&all);
    if(*supplied(0)!=t->stamp||*supplied(1)!=t->stamp+1)abort();
#ifdef MAIN_TLS
    if(own!=t->stamp)abort();
#endif
    return NULL;
}
static int ids(struct dl_phdr_info *i,size_t n,void *data){
    (void)n;
    unsigned *mask=data;
    if(!i->dlpi_name)return 0;
    if(strstr(i->dlpi_name,"libtc.so")){
#ifdef OWNTLS
        if(i->dlpi_tls_modid!=BASE)exit(34);
#else
        if(i->dlpi_tls_modid!=0)exit(35);
#endif
        *mask|=1;
    }else if(strstr(i->dlpi_name,"libtp.so")){
#ifdef OWNTLS
        if(i->dlpi_tls_modid!=BASE+1)exit(36);
#else
        if(i->dlpi_tls_modid!=BASE)exit(37);
#endif
        *mask|=2;
    }
    return 0;
}
int main(int argc,char **argv){
    if(argc==2 && strcmp(argv[1],"collision-control")==0){
        puts("reference reached main on ambiguous TLS fixture");
        return 0;
    }
    if(!consumer_ready())return 21;
    unsigned mask=0;
    dl_iterate_phdr(ids,&mask);
    if(mask!=3)return 22;
    struct trial v[5]={0};pthread_t th[4];
    if(pthread_barrier_init(&all,NULL,5))return 23;
    for(int i=0;i<4;i++){v[i].stamp=450+i;if(pthread_create(&th[i],NULL,run,&v[i]))return 24;}
    v[4].stamp=499;v[4].main_thread=1;run(&v[4]);
    for(int i=0;i<4;i++)if(pthread_join(th[i],NULL))return 25;
    for(int i=0;i<5;i++){
        if(v[i].a%64 || v[i].a==v[i].b)return 26;
        for(int j=0;j<i;j++)if(v[i].a==v[j].a||v[i].b==v[j].b)return 27;
    }
    puts("constructors, two GD TLS imports, 5 distinct live threads");
    return 0;
}
