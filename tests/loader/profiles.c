#define _GNU_SOURCE
#include <stdio.h>
#include <unistd.h>
#include <dlfcn.h>
#include <link.h>
#include <stdlib.h>
#include <errno.h>
#include <string.h>
int visible_ping(int x) { return x+40; }
static void drain(void) {
    char *e=dlerror();
    printf("err=%s clear=%d\n",e?e:"-",!dlerror());
}
static void probe(void *h,const char *name) {
    struct link_map *m=0;
    int i=dlinfo(h,RTLD_DI_LINKMAP,&m);
    printf("%s: map=%d identity=%d base=%d ld=%d prev=%d next=%d\n",
        name,i,m==(void *)h,m&&m->l_addr!=0,m&&m->l_ld!=0,m&&!!m->l_prev,m&&!!m->l_next);
    int put=dlsym(h,"puts")==puts;
    int env=dlsym(h,"environ")==&environ;
    int ping=dlsym(h,"visible_ping")==visible_ping;
    printf("puts=%d ping=%d env=%d\n",put,ping,env);
    drain();
    printf("bad=%d\n",dlinfo(h,99,&m));drain();
    printf("close=%d\n",dlclose(h)); drain();
}
int main(void) {
    drain();
    void *p=dlopen(NULL,RTLD_NOW);
    printf("main=%d\n",!!p);drain();
    if(p)probe(p,"main");
    void *c=dlopen("libc.so",RTLD_NOW|RTLD_NOLOAD);
    printf("core=%d\n",!!c);drain();
    if(c)probe(c,"libc");
    printf("default=%d\n",dlsym(RTLD_DEFAULT,"puts")==puts);drain();
    printf("next=%d\n",dlsym(RTLD_NEXT,"puts")==puts);drain();
    printf("absent=%d\n",!!dlsym(RTLD_DEFAULT,"velc_no_item"));drain();
    printf("noload=%d\n",!!dlopen("velc_no_library.so",RTLD_NOW|RTLD_NOLOAD));drain();
    return 0;
}
