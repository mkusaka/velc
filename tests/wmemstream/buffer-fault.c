#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <wchar.h>
#include <errno.h>
#include <string.h>

static int deny,count,rejected_free;
static const char *borrowed;
void *__real_realloc(void *,size_t);
void __real_free(void *);
void *__wrap_realloc(void *p,size_t n) {
    count++;
    if(deny){errno=ENOMEM;return NULL;}
    return __real_realloc(p,n);
}
void __wrap_free(void *p) {
    if(p!=NULL && p==borrowed){rejected_free++;return;}
    __real_free(p);
}
int main(void) {
    for(int close_now=0;close_now<2;close_now++) {
        char buf[42];
        memset(buf,0x5c,sizeof buf);
        borrowed=buf+1;
        wchar_t *s=NULL; size_t len=88;
        FILE *f=open_wmemstream(&s,&len);
        if(!f || setvbuf(f,buf+1,_IOFBF,40))return 1;
        wchar_t *initial=s;
        deny=1; count=0;
        if(fputwc(L'q',f)==WEOF||len||s!=initial||s[0]||count||__fpending(f)!=1)return 2;
        if(close_now) {
            if(fclose(f)!=EOF || errno!=ENOMEM || len || s!=initial || s[0] || count!=1)return 3;
        } else {
            if(fflush(f)!=EOF||!ferror(f)||errno!=ENOMEM||len||s!=initial||s[0]||
               count!=1||__fpending(f)!=1)return 4;
            deny=0;
            clearerr(f);
            if(fflush(f)||__fpending(f)||len!=1||s[0]!=L'q'||s[1]||count!=2||fclose(f))return 5;
        }
        if(rejected_free||buf[0]!=0x5c||buf[41]!=0x5c)return 6;
        deny=0; free(s);
    }
    return 0;
}
