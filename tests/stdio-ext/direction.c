#define _GNU_SOURCE 1
#include <stdio_ext.h>
#include <locale.h>
#include <wchar.h>
#include <stdlib.h>

static void report(const char *name, FILE *f) {
    flockfile(f);
    printf("%s %d %d\n",name,__freading(f),__fwriting(f));
    funlockfile(f);
}
static int test(void) {
    char text[]="abc";
    FILE *ro=fmemopen(text,3,"r"),*wo=fmemopen(text,3,"w");
    if(!ro||!wo)return 1;
    report("readonly",ro);report("writeonly",wo);
    if(fclose(ro)||fclose(wo))return 2;
    FILE *f=tmpfile();
    if(!f)return 3;
    report("neutral",f);
    if(fwrite(text,1,0,f))return 4;
    report("write-empty",f);
    if(fflush(f))return 5;
    report("flush-neutral",f);
    if(fputc('a',f)==EOF||fputs("bc",f)<0)return 6;
    report("write",f);
    if(fseek(f,0,SEEK_SET))return 7;
    report("seek-neutral",f);
    if(fgetc_unlocked(f)!='a'||fgetc(f)!='b'||fgetc(f)!='c'||fgetc(f)!=EOF)return 8;
    report("read-eof",f);
    clearerr(f);
    report("clearerr-no-direction",f);
    if(__fpurge(f))return 9;
    report("purge-neutral",f);
    if(ungetc('X',f)!='X'||fgetc(f)!='X')return 10;
    report("push-read-empty",f);
    if(fclose(f))return 11;
    f=tmpfile();
    if(!f||fwide(f,1)<1)return 12;
    report("wide-neutral",f);
    if(fputwc(L'a',f)==WEOF)return 13;
    report("wide-write",f);
    if(fseek(f,0,SEEK_SET)||fgetwc(f)!=L'a')return 14;
    report("wide-read",f);
    return fclose(f)!=0;
}
int main(void) {
    if(test()) return 20;
    if(!setlocale(LC_ALL,"C.UTF-8")) return 21;
    return test();
}
