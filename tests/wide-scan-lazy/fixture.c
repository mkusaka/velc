#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <wchar.h>

static int denial, calls;
void *__real_malloc(size_t);
void *__real_calloc(size_t,size_t);
void *__real_realloc(void *,size_t);
void *__wrap_malloc(size_t n) {
    if (denial) { ++calls; errno=ENOMEM; return NULL; }
    return __real_malloc(n);
}
void *__wrap_calloc(size_t n,size_t z) {
    if (denial) { ++calls; errno=ENOMEM; return NULL; }
    return __real_calloc(n,z);
}
void *__wrap_realloc(void *p,size_t n) {
    if (denial) { ++calls; errno=ENOMEM; return NULL; }
    return __real_realloc(p,n);
}
static int scan(const wchar_t *s, int style) {
    int out=-77, n=-88, r=-99;
    wchar_t ch=0xFFFF;
    errno=41;
    if(style==0) r=swscanf(s,L"%1d%n",&out,&n);
    if(style==1) r=swscanf(s,L"%1lc%n",&ch,&n);
    if(style==2) r=swscanf(s,L"%n",&n);
    if(style==3) r=swscanf(s,L"%lc %lc",&ch,&ch);
    if(style==4) r=swscanf(s,L"%lc",&ch);
    int err=errno;
    if(denial){
        if(style==0) return !(r==1&&out==7&&n==1&&err==41);
        if(style==1) return !(r==1&&ch==0x03b2&&n==1&&err==41);
        if(style==2) return !(r==0&&n==0&&err==41);
        if(style==3) return !(r==1&&ch==0x03b2&&err==EILSEQ);
        if(style==4) return !(r==EOF&&ch==0xFFFF&&err==EILSEQ);
    }
    printf("%d %d %d %d %x %d\n",style,r,out,n,(unsigned)ch,err);
    return 0;
}
static void *worker(void *base) {
    const wchar_t *big=base;
    const wchar_t invalid_after_digit[]={L'7',0xD800,0};
    const wchar_t invalid_after_text[]={0x03B2,0xD800,0};
    const wchar_t invalid_first[]={0xD800,0};
    denial=1;
    int bad=scan(big,0)|scan(invalid_after_digit,0)|scan(invalid_after_text,1)|
            scan(invalid_first,2)|scan(invalid_after_text,3)|scan(invalid_first,4);
    denial=0;
    return (void *)(uintptr_t)(bad||calls!=0);
}
int main(int argc,char **argv) {
    (void)argv;
    if(!setlocale(LC_ALL,"C.UTF-8"))return 2;
    const size_t nn=1u<<20;
    wchar_t *big=mmap(NULL,nn*sizeof(*big),PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(big==MAP_FAILED)return 2;
    big[0]=L'7';
    for(size_t n=1;n+1<nn;++n)big[n]=L'8';
    big[nn-1]=0;
    if(argc==1){
        wchar_t s[]={0x03B2,0x20AC,0x1F600,L' ',L'X',0};
        int n=-2,m=-3;
        wchar_t a[4]={0},b=0;
        int r=swscanf(s,L"%3l[^ ]%n %lc%n",a,&n,&b,&m);
        printf("unicode %d %d %d %x %x %x %x\n",r,n,m,(unsigned)a[0],(unsigned)a[1],(unsigned)a[2],(unsigned)b);
        scan(big,0);
        scan(s,1);
        if(munmap(big,nn*sizeof(*big)))return 2;
        return 0;
    }
    const size_t page=4096, stack_bytes=16384;
    unsigned char *mem=mmap(NULL,stack_bytes+2*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED||mprotect(mem+page,stack_bytes,PROT_READ|PROT_WRITE))return 2;
    pthread_attr_t attr;
    pthread_t thread;
    void *answer=0;
    if(pthread_attr_init(&attr)||pthread_attr_setstack(&attr,mem+page,stack_bytes)||
       pthread_create(&thread,&attr,worker,big)||pthread_join(thread,&answer)||
       pthread_attr_destroy(&attr)) return 2;
    return ((answer!=0)||munmap(mem,stack_bytes+2*page)||munmap(big,nn*sizeof(*big)));
}
