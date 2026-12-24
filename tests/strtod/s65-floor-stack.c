#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <wchar.h>

enum { PAGE=4096, STACK=16384 };
struct Result { unsigned char b[10]; int err,flags; };
struct Input {
    const char *narrow;
    const wchar_t *wide;
    size_t n;
    struct Result out[4];
};
static void *entry(void *arg) {
    struct Input *a=arg;
    uint16_t saved,cw;
    if(fesetround(FE_DOWNWARD)) return (void *)(uintptr_t)1;
    __asm__ volatile("fnstcw %0":"=m"(saved)::"memory");
    cw=(uint16_t)(saved & ~0x300u);
    __asm__ volatile("fldcw %0"::"m"(cw):"memory");
    for(unsigned op=0;op<4;op++) {
        int count=-1, ok=1;
        char *end;
        wchar_t *wend;
        long double out=0;
        if(feclearexcept(FE_ALL_EXCEPT) || feraiseexcept(FE_DIVBYZERO))
            return (void *)(uintptr_t)2;
        errno=91;
        switch(op) {
        case 0: out=strtold(a->narrow,&end);count=(int)(end-a->narrow);break;
        case 1: out=wcstold(a->wide,&wend);count=(int)(wend-a->wide);break;
        case 2: ok=sscanf(a->narrow,"%Lf%n",&out,&count);break;
        default: ok=swscanf(a->wide,L"%Lf%n",&out,&count);break;
        }
        int err=errno, flags=fetestexcept(FE_ALL_EXCEPT);
        uint16_t after;
        __asm__ volatile("fnstcw %0":"=m"(after)::"memory");
        if(count!=(int)a->n || ok!=1 || after!=cw
            || (flags&(FE_DIVBYZERO|FE_INEXACT))!=(FE_DIVBYZERO|FE_INEXACT))
            return (void *)(uintptr_t)3;
        a->out[op].err=err;
        a->out[op].flags=flags;
        memcpy(a->out[op].b,&out,10);
    }
    __asm__ volatile("fldcw %0"::"m"(saved):"memory");
    return NULL;
}
int main(void) {
    static const char *const values[]={
        "1.8225997e-4951", "1.822599765941237e-4951",
"2.733899648911855951896304450214564862299288111770172507790735365271278766475048302607170531469370404E-4951",
"4.556499414853093253160507417024274770498813519616954179651225608785464610791747171011950885782284006E-4951",
    };
    for(unsigned k=0;k<4;k++) {
        size_t n=strlen(values[k]);
        char *a=mmap(NULL,3*PAGE,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
        char *b=mmap(NULL,3*PAGE,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
        char *m=mmap(NULL,STACK+2*PAGE,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
        if(a==MAP_FAILED || b==MAP_FAILED || m==MAP_FAILED
           || mprotect(a+PAGE,PAGE,PROT_READ|PROT_WRITE)
           || mprotect(b+PAGE,PAGE,PROT_READ|PROT_WRITE)
           || mprotect(m+PAGE,STACK,PROT_READ|PROT_WRITE)) return 1;
        char *s=a+2*PAGE-(n+1);
        wchar_t *w=(wchar_t *)(b+2*PAGE)-(n+1);
        memcpy(s,values[k],n+1);
        for(size_t j=0;j<=n;j++) w[j]=(unsigned char)s[j];
        if(mprotect(a+PAGE,PAGE,PROT_READ)||mprotect(b+PAGE,PAGE,PROT_READ)) return 2;
        struct Input probe={.narrow=s,.wide=w,.n=n};
        pthread_t th;pthread_attr_t attr;void *ret;
        if(pthread_attr_init(&attr)||pthread_attr_setstack(&attr,m+PAGE,STACK)
            ||pthread_create(&th,&attr,entry,&probe)||pthread_join(th,&ret)) return 3;
        if(ret) return 10+(int)(uintptr_t)ret;
        if(pthread_attr_destroy(&attr)||munmap(m,STACK+2*PAGE)
            ||munmap(a,3*PAGE)||munmap(b,3*PAGE)) return 4;
        for(unsigned i=0;i<4;i++) {
            if(probe.out[i].err!=ERANGE) return 5;
            printf("%u:%d:%02x:",k,probe.out[i].err,probe.out[i].flags);
            for(unsigned j=0;j<10;j++) printf("%02x",probe.out[i].b[j]);
            puts("");
        }
    }
    puts("Sixteen binary80 floor conversions under separate read-only source guards and a 16 KiB stack");
    return 0;
}
