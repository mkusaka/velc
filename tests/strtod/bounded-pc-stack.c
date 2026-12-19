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

static char input[330];
static wchar_t wide[330];
static unsigned char bits[4][10];
static int flags[4];
static void *entry(void *arg) {
    size_t n = *(size_t *)arg;
    uint16_t saved, cw;
    if (fesetround(FE_UPWARD)) return (void *)(uintptr_t)1;
    __asm__ volatile("fnstcw %0" : "=m"(saved) :: "memory");
    cw = (uint16_t)(saved & ~0x300u);
    __asm__ volatile("fldcw %0" :: "m"(cw) : "memory");
    for (unsigned op=0; op<4; ++op) {
        int count=-1, ok=1;
        char *e;
        wchar_t *w;
        long double out=0;
        if (feclearexcept(FE_ALL_EXCEPT) || feraiseexcept(FE_DIVBYZERO))
            return (void *)(uintptr_t)2;
        errno=91;
        switch(op) {
        case 0: out=strtold(input,&e); count=(int)(e-input); break;
        case 1: out=wcstold(wide,&w); count=(int)(w-wide); break;
        case 2: ok=sscanf(input,"%Lf%n",&out,&count); break;
        default: ok=swscanf(wide,L"%Lf%n",&out,&count); break;
        }
        uint16_t after;
        __asm__ volatile("fnstcw %0" : "=m"(after) :: "memory");
        if (count!=(int)n || ok!=1 || errno!=91 || after!=cw)
            return (void *)(uintptr_t)3;
        flags[op]=fetestexcept(FE_ALL_EXCEPT);
        if (!(flags[op]&FE_DIVBYZERO)) return (void *)(uintptr_t)4;
        memcpy(bits[op],&out,10);
    }
    __asm__ volatile("fldcw %0" :: "m"(saved) : "memory");
    return NULL;
}
int main(void) {
    input[0]='1'; input[1]='.';
    for (unsigned i=2;i<320;i++) input[i]=(char)('1'+(i%9));
    memcpy(input+320,"e241",5);
    size_t n=strlen(input);
    for(size_t i=0;i<=n;i++) wide[i]=(unsigned char)input[i];
    pthread_t th; pthread_attr_t attr; void *ret;
    void *guard=mmap(NULL,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(guard==MAP_FAILED || mprotect((char *)guard+4096,16384,PROT_READ|PROT_WRITE)
       || pthread_attr_init(&attr)
       || pthread_attr_setstack(&attr,(char *)guard+4096,16384)
       || pthread_create(&th,&attr,entry,&n) || pthread_join(th,&ret) || ret)
        return 1;
    if (pthread_attr_destroy(&attr) || munmap(guard,24576)) return 2;
    for(unsigned op=0;op<4;op++) {
        printf("%02x:",flags[op]);
        for(unsigned i=0;i<10;i++) printf("%02x",bits[op][i]);
        puts("");
    }
    return 0;
}
