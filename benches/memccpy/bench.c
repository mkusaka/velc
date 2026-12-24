#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

/* Same externally resolved public call site in all four builds. */
extern void *memccpy(void *restrict, const void *restrict, int, size_t);
static _Alignas(64) unsigned char a[65536+128], b[65536+128];
static const size_t sizes[] = {0,1,8,16,64,127,128,129,256,2048,4096,65536};

static uint64_t ticks(unsigned *cpu) {
    unsigned lo,hi,id;
    __asm__ volatile("lfence; rdtscp; lfence" : "=a"(lo), "=d"(hi), "=c"(id) :: "memory");
    *cpu=id;
    return ((uint64_t)hi<<32)|lo;
}

enum { TEST=0xa7, CANARY=0x5a };
static unsigned srcbyte(size_t i) { return (i*73u + 19u) & 0x7f; }

/* Independently scan for first byte, compare actual pointer (no subtraction on
   unexpected results), the entire writable row, and unchanged source. */
static int check(unsigned char *dst, unsigned char *src, size_t n, size_t capacity, unsigned layout, unsigned mode) {
    for(size_t j=0;j<capacity;j++){src[j]=srcbyte(j);dst[j]=CANARY;}
    if(n && mode) {
        src[mode==1 ? n>4 ? 3 : 0 : n-1]=TEST;
        if(mode==1 && n>8) src[n-1]=TEST;
    }
    size_t first=0;
    while(first<n && src[first]!=TEST) ++first;
    size_t count=first==n ? n : first+1;
    unsigned char *want=first==n ? NULL : dst+count;
    void *got=memccpy(dst,src,layout ? TEST-256 : TEST+256,n);
    if(got!=want) return 0;
    for(size_t j=0;j<capacity;j++){
        unsigned x = (n && mode && (j == (mode==1 ? n>4 ? 3 : 0 : n-1)
                      || (mode==1 && n>8 && j==n-1))) ? TEST : srcbyte(j);
        if(src[j]!=x || dst[j]!=(j<count ? x : CANARY)) return 0;
    }
    return 1;
}

static int guards(void) {
    static const size_t nlist[]={0,1,7,8,15,16,31,32,63,64,127,128,129,255,256,2047,2048,4096};
    long pg=sysconf(_SC_PAGESIZE);
    if(pg<4096) return 0;
    unsigned char *s=mmap(NULL,(size_t)pg*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    unsigned char *d=mmap(NULL,(size_t)pg*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(s==MAP_FAILED||d==MAP_FAILED || mprotect(s+pg,pg,PROT_READ|PROT_WRITE)
      || mprotect(d+pg,pg,PROT_READ|PROT_WRITE)) return 0;
    for(size_t i=0;i<sizeof(nlist)/sizeof(*nlist);i++) {
        size_t n=nlist[i];
        for(unsigned edge=0;edge<2;edge++)
          for(unsigned mode=0;mode<3;mode++) {
            size_t off=edge ? (size_t)pg-n : 0;
            if(!check(d+pg+off,s+pg+off,n,n,edge,mode)) return 0;
          }
    }
    return munmap(s,(size_t)pg*3)==0 && munmap(d,(size_t)pg*3)==0;
}

int main(void) {
    if(!guards()) return 1;
    puts("n,layout,mode,iters,tsc");
    for(size_t k=0;k<sizeof(sizes)/sizeof(*sizes);k++)
      for(unsigned layout=0;layout<2;layout++)
        for(unsigned mode=0;mode<(sizes[k] ? 3u : 1u);mode++) {
            size_t n=sizes[k], iters=2000000/(mode==1 ? 1 : (n/32+1));
            if(iters>200000) iters=200000;
            unsigned char *s=a+64+(layout ? 1:0), *d=b+64+(layout ? 13:0);
            a[s-a-1]=CANARY; b[d-b-1]=CANARY;
            if(!check(d,s,n,n+32,layout,mode)||a[s-a-1]!=CANARY||b[d-b-1]!=CANARY)
              return 2;
            for(unsigned j=0;j<128;j++) (void)memccpy(d,s,TEST,n);
            unsigned cpu1,cpu2;
            uint64_t t=ticks(&cpu1);
            for(size_t j=0;j<iters;j++) (void)memccpy(d,s,TEST,n);
            uint64_t elapsed=ticks(&cpu2)-t;
            if(cpu1!=cpu2 || !elapsed) return 3;
            printf("%zu,%u,%u,%zu,%llu\n",n,layout,mode,iters,(unsigned long long)elapsed);
        }
    return ferror(stdout)!=0;
}
