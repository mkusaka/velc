#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
static int armed,calls;
void *__real_realloc(void *,size_t);
void *__wrap_realloc(void *p,size_t n)
{
    if(armed){++calls;errno=ENOMEM;return 0;}
    return __real_realloc(p,n);
}
int main(void)
{
    char raw[120]; memset(raw,'x',sizeof raw); raw[63]='\n'; raw[64]='?';
    FILE *f=tmpfile();
    if(!f||fwrite(raw,1,sizeof raw,f)!=sizeof raw||fflush(f)||fseek(f,0,SEEK_SET))return 1;
    char *p=malloc(64),*saved=p; size_t cap=64;
    if(!p)return 2;
    memset(p,'z',cap);
    armed=1;
    if(getline(&p,&cap,f)!=-1||errno!=ENOMEM||!ferror(f)||feof(f)||calls!=2||
        p!=saved||cap!=64||ftell(f)!=63||memcmp(p,raw,63)||p[63]!='z')return 3;
    armed=0;
    clearerr(f);
    if(getline(&p,&cap,f)!=1||p[0]!='\n'||p[1]||ftell(f)!=64||fgetc(f)!='?')return 4;
    free(p);
    return fclose(f)!=0;
}
