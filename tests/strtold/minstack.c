#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <sys/mman.h>
#include <locale.h>
#include <fenv.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
static char wide[20000];
static char deep[20000];
static void *entry(void *arg){
    char *end;
    struct Case {const char *s; long double expected;int err;};
    const struct Case cases[]={
      {"12",12.0L,91},{"12.375",12.375L,91},
      {"-0x1.4p2",-5.0L,91},{"1e-4951",0.0L,ERANGE},
      {wide,12.375L,91},{deep,0.0L,ERANGE},
    };
    for(unsigned k=0;k<sizeof cases/sizeof *cases;k++){
        errno=91;
        long double got=k&1?strtold_l(cases[k].s,&end,(locale_t)arg):strtold(cases[k].s,&end);
        if(got!=cases[k].expected||*end||errno!=cases[k].err) return (void *)(uintptr_t)(k+1);
    }
    return 0;
}
int main(void){
    memset(wide,'0',sizeof(wide));
    memcpy(wide+sizeof(wide)-7,"12.375",7);
    memset(deep,'1',sizeof(deep));
    memcpy(deep+sizeof(deep)-8,"e-27000",8);
    pthread_t thread;
    pthread_attr_t attr;
    void *ret=0;
    void *guarded=mmap(0,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(guarded==MAP_FAILED||mprotect((char*)guarded+4096,16384,PROT_READ|PROT_WRITE))return 12;
    locale_t utf=newlocale(LC_ALL_MASK,"C.UTF-8",0);
    if(!utf)return 13;
    if(pthread_attr_init(&attr) || pthread_attr_setstack(&attr,(char*)guarded+4096,16384)) return 10;
    if(pthread_create(&thread,&attr,entry,(void*)utf) || pthread_join(thread,&ret)) return 11;
    munmap(guarded,24576);
    freelocale(utf);
    return (int)(uintptr_t)ret;
}
