#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>
#include <locale.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
struct narrow {unsigned char a; signed char n; unsigned char z;};
struct shorty {unsigned short a; short n; unsigned short z;};
struct longy {unsigned long a; long n; unsigned long z;};
struct inty {unsigned int a; int n; unsigned int z;};
static int inputs(int mode){
    const char bytes[]="\xc3\xa9\xe7\x8c\xab 42 \xce\xb2! Z?";
    struct narrow a={99,-1,77};
    struct shorty b={99,-1,77};
    struct longy c={99,-1,77};
    struct inty d={99,-1,77};
    int n=0,r; char *p=NULL; wchar_t *w=NULL;
    const wchar_t format[]=L"%2ms%hhn %d%hn %2mls%ln %*1lc%n";
    errno=95;
    if(mode==0)r=swscanf(L"\u00e9\u732b 42 \u03b2! Z?",format,&p,&a.n,&n,&b.n,&w,&c.n,&d.n);
    else if(mode==1) {
        FILE *f=tmpfile();
        if(!f||write(fileno(f),bytes,sizeof bytes-1)!=(ssize_t)(sizeof bytes-1)||lseek(fileno(f),0,SEEK_SET))return 1;
        errno=95;
        r=fwscanf(f,format,&p,&a.n,&n,&b.n,&w,&c.n,&d.n);
        if(ftell(f)!=14||fgetwc(f)!=L'?'||fclose(f))return 2;
    } else {
        r=sscanf(bytes,"%5ms%hhn %d%hn %3mls%ln %*1lc%n",&p,&a.n,&n,&b.n,&w,&c.n,&d.n);
    }
    if(r!=3||!p||!w||n!=42||strcmp(p,"\xc3\xa9\xe7\x8c\xab")||wcscmp(w,L"\u03b2!"))return 3;
    if(a.a!=99||a.z!=77||b.a!=99||b.z!=77||c.a!=99||c.z!=77||d.a!=99||d.z!=77)return 4;
    if(a.n!=(mode==2?5:2)||b.n!=(mode==2?8:5)||c.n!=(mode==2?12:8)||d.n!=(mode==2?14:10))return 5;
    printf("%d:%d,%d,%ld,%d\n",mode,(int)a.n,(int)b.n,c.n,d.n);
    free(p);free(w);return 0;
}
int main(void){
 if(!setlocale(LC_ALL,"C.UTF-8"))return 6;
 for(int i=0;i<3;i++){int r=inputs(i);if(r)return 10*i+r;}
 return 0;
}
