/* Defined byte/wchar arrays, actual usable returned pointers; no probing of
 * pointer representations, unrelated live objects or inaccessible memory. */
#define _GNU_SOURCE
#include <errno.h>
#include <libgen.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
static char env[]="VELC_PTR_FIXTURE=ABCD";
int main(void){
    unsigned checks=0;
    if(putenv(env))return 2;
    if(getenv("VELC_PTR_FIXTURE")!=env+17||strcmp(env+17,"ABCD"))return 3;
    env[17]='Z';if(strcmp(getenv("VELC_PTR_FIXTURE"),"ZBCD"))return 4;
    for(size_t n=0;n<=128;n++)for(size_t off=0;off<=5;off++)for(size_t i=0;i<=n;i++){
        unsigned char from[144],dest[144];memset(from,4,sizeof from);memset(dest,33,sizeof dest);
        unsigned char *p=from+off,*q=dest+off;
        if(i<n){p[i]=129;p[n-1]=129;}
        if(memchr(p,-127,n)!=(i<n?p+i:NULL)||memrchr(p,0x181,n)!=(i<n?p+n-1:NULL))return 5;
        void *r=memccpy(q,p,129,n);size_t m=i<n?i+1:n;
        if(r!=(i<n?q+m:NULL)||memcmp(q,p,m)||q[m]!=33)return 6;
        if(mempcpy(q,p,n)!=q+n||memcmp(q,p,n))return 7;
        if(i<n){unsigned char *s=memchr(p,129,n);*s=87;if(p[i]!=87)return 8;}
        checks++;
    }
    for(size_t n=1;n<=96;n++)for(size_t i=0;i<n;i++){
        wchar_t w[100],dst[100];for(size_t j=0;j<n;j++)w[j]=L'k';w[n]=0;w[i]=L'z';
        if(wcschr(w,L'z')!=w+i||wcschr(w,0)!=w+n||wcsstr(w,L"z")!=w+i)return 9;
        if(wcpncpy(dst,w,n+1)!=dst+n||wcscmp(w,dst))return 10;
        wchar_t *save=0;w[i]=L'_';wchar_t *t=wcstok(w,L"_",&save);
        if(t!=(i==0?(n==1?NULL:w+1):w))return 11;
        checks++;
    }
    char path[]="prefix/a/leaf";if(basename(path)!=path+9)return 12;
    if(unsetenv("VELC_PTR_FIXTURE")||getenv("VELC_PTR_FIXTURE"))return 13;
    printf("PASS six checked address adapters: %u native byte/wide rows; caller-owned path and environment\n",checks);
    return 0;
}
