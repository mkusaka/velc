#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <stddef.h>

static unsigned calls, reject;
static size_t sizes[2];
void *__real_realloc(void *,size_t);
void *__wrap_realloc(void *p,size_t n)
{
    if(reject && calls<2){
        sizes[calls++]=n;
        if(calls<=reject){errno=ENOMEM;return 0;}
    }
    return __real_realloc(p,n);
}
int main(void)
{
    const unsigned char bytes[]={'p','a','b',0xe4,'?'};
    FILE *f=tmpfile();
    if(!f||fwrite(bytes,1,sizeof bytes,f)!=sizeof bytes||fflush(f)||fseek(f,0,SEEK_SET)||fgetc(f)!='p')return 1;
    size_t cap=1;
    char *p=malloc(cap), *old=p;
    if(!p)return 2;
    p[0]='z';
    reject=2;
    ssize_t n=getdelim(&p,&cap,0xe4,f);
    if(n!=-1||errno!=ENOMEM||!ferror(f)||feof(f)||calls!=2||
        sizes[0]!=5||sizes[1]!=5||p!=old||cap!=1||p[0]!='a'||ftell(f)!=2)return 3;
    reject=0; clearerr(f);
    if(getdelim(&p,&cap,0xe4,f)!=2||p[0]!='b'||(unsigned char)p[1]!=0xe4||
        p[2]||ftell(f)!=4||fgetc(f)!='?')return 4;
    free(p); if(fclose(f))return 5;
    f=tmpfile();
    if(!f||setvbuf(f,0,_IONBF,0)||fwrite(bytes,1,sizeof bytes,f)!=sizeof bytes||
        fflush(f)||fseek(f,0,SEEK_SET))return 6;
    p=0;cap=0;reject=1;calls=0;
    if(getdelim(&p,&cap,0xe4,f)!=5||calls!=2||sizes[0]!=3||sizes[1]!=2||
        ftell(f)!=5||p[5]||ferror(f)||!feof(f))return 7;
    reject=0; free(p);
    if(fclose(f))return 8;
    puts("legacy getdelim realloc retries and committed cached prefix passed");
    return 0;
}
