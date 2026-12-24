#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
static void *thread(void*p){
 void*h=dlopen((const char*)p,RTLD_NOW|RTLD_LOCAL);if(!h)return (void*)1;
 int(*v)(void)=(int(*)(void))dlsym(h,"value0");
 if(!v||v()!=3||dlclose(h))return (void*)2;return NULL;
}
void record(int x){(void)x;}
int main(int n,char **a){
 if(n!=2)return 2;size_t pg=(size_t)sysconf(_SC_PAGESIZE),lim=16384;
 if(pg!=4096)return 3;
 unsigned char *map=mmap(NULL,lim+2*pg,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(map==MAP_FAILED||mprotect(map+pg,lim,PROT_READ|PROT_WRITE))return 4;
 pthread_attr_t attr;pthread_t id;void*r=NULL;
 if(pthread_attr_init(&attr)||pthread_attr_setstack(&attr,map+pg,lim)||
    pthread_create(&id,&attr,thread,a[1])||pthread_join(id,&r)||r)return 5;
 pthread_attr_destroy(&attr);if(munmap(map,lim+pg*2))return 6;puts("16 KiB worker opened and resolved the entire original chain");return 0;
}
