#define _GNU_SOURCE
#include <ctype.h>
#include <locale.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#ifdef HOSTED
#include <dlfcn.h>
#endif
typedef const unsigned short **(*maskfn)(void);
typedef const int32_t **(*casefn)(void);
#ifndef HOSTED
extern const unsigned short **__ctype_b_loc(void);
extern const int32_t **__ctype_tolower_loc(void);
extern const int32_t **__ctype_toupper_loc(void);
#endif
static maskfn mb;
static casefn lo,up;
static const unsigned short **mp;
static const int32_t **lp,**uptr;
static int failures;
static void probe(void) {
    if(mb()!=mp||lo()!=lp||up()!=uptr){failures=1;return;}
    const unsigned short *m=*mp;
    const int32_t *l=*lp,*u=*uptr;
    for(int i=-128;i<=255;i++){
        unsigned char bytes[2]={(unsigned char)m[i],(unsigned char)(m[i]>>8)};
        uint32_t row[2]={(uint32_t)l[i],(uint32_t)u[i]};
        if(fwrite(bytes,sizeof bytes,1,stdout)!=1||fwrite(row,sizeof row,1,stdout)!=1)failures=1;
        if((i<0||i>127)&&(m[i]||l[i]||u[i]))failures=1;
        if(i>=0&&i<128&&(l[i]!=tolower(i)||u[i]!=toupper(i)))failures=1;
    }
}
static void *child(void *ignore){
    (void)ignore;
    locale_t p=newlocale(LC_CTYPE_MASK,"C",0);
    if(!p||!uselocale(p))failures=1;
    else{probe();uselocale(LC_GLOBAL_LOCALE);freelocale(p);}
    return 0;
}
int main(int argc,char **argv) {
#ifdef HOSTED
    if(argc!=2)return 2;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if(!h)return 3;
    mb=(maskfn)dlsym(h,"__ctype_b_loc");lo=(casefn)dlsym(h,"__ctype_tolower_loc");up=(casefn)dlsym(h,"__ctype_toupper_loc");
#else
    (void)argc;(void)argv;
    mb=__ctype_b_loc;lo=__ctype_tolower_loc;up=__ctype_toupper_loc;
#endif
    if(!mb||!lo||!up)return 4;
    mp=mb();lp=lo();uptr=up();
    if(!mp||!lp||!uptr||!*mp||!*lp||!*uptr||lp==uptr||*lp==*uptr)return 5;
    const char *list[]={"C","POSIX","C.UTF-8"};
    for(unsigned i=0;i<3;i++){if(!setlocale(LC_ALL,list[i]))return 6;probe();}
    pthread_t t;
    if(pthread_create(&t,0,child,0)||pthread_join(t,0))return 7;
    return failures;
}
