#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdint.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>

static unsigned deny, hits, frees;
static void *owned;
void *__real_realloc(void *,size_t);
void __real_free(void *);
void *__wrap_realloc(void *p,size_t n) {
    hits++;
    if(deny) {errno=ENOMEM; return NULL;}
    void *q=__real_realloc(p,n);
    if(q) owned=q;
    return q;
}
void __wrap_free(void *p) {
    if(p && p==owned) {frees++;owned=NULL;}
    __real_free(p);
}
int main(void) {
    char contents[]="a\nlong unmatched tail";
    char back[24];
    FILE *f=fmemopen(contents,sizeof(contents)-1,"r");
    if(!f||setvbuf(f,back,_IOFBF,sizeof(back)))return 1;
    deny=1;
    size_t len=777;
    const char *p=fgetln(f,&len);
    if(!p||len!=2||memcmp(p,"a\n",2)||hits||
       (uintptr_t)p<(uintptr_t)back||(uintptr_t)p>(uintptr_t)(back+sizeof(back)-2))return 2;
    len=555;
    if(fgetln(f,&len)||len!=555||errno!=ENOMEM||!ferror(f)||feof(f)||!hits)return 3;
    clearerr(f); deny=0;
    p=fgetln(f,&len);
    if(!p || p!=owned || len!=19 || memcmp(p,"long unmatched tail",19) || !feof(f))return 4;
    if(fclose(f)||frees!=1||owned)return 5;
    return 0;
}
