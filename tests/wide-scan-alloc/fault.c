#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <string.h>
#include <wchar.h>
static unsigned deny, reclaimed;
static void *owned;
void *__real_malloc(size_t);
void *__real_realloc(void *,size_t);
void __real_free(void *);
void *__wrap_malloc(size_t n){
 if(deny==1){errno=ENOMEM;return NULL;}
 void *p=__real_malloc(n);if(deny==2&&n==124)owned=p;return p;
}
void *__wrap_realloc(void *p,size_t n){
 if(deny==2&&p==owned){errno=ENOMEM;return NULL;}
 return __real_realloc(p,n);
}
void __wrap_free(void *p){
 if(p&&p==owned){reclaimed++;owned=NULL;}
 __real_free(p);
}
int main(void){
 char src[65]; wchar_t marker;memset(src,'z',64);src[64]=0;
 FILE *f=fmemopen(src,64,"r");if(!f)return 1;
 wchar_t *out=&marker;deny=1;errno=0;
 if(fwscanf(f,L"%mls",&out)!=EOF||out!=&marker||errno!=ENOMEM||ftell(f)!=0)return 2;
 deny=2;errno=0;
 if(fwscanf(f,L"%ml[z]",&out)!=EOF||out!=&marker||errno!=ENOMEM||ftell(f)!=31||reclaimed!=1||owned)return 3;
 deny=0;
 if(fwscanf(f,L"%mls",&out)!=1||wcslen(out)!=33)return 4;
 free(out);return fclose(f)!=0;
}
