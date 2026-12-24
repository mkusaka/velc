// Same-valid-input pairing of the real Two-Way routines; no mutated executable.
#define _GNU_SOURCE 1
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static uint32_t state=UINT32_C(1700716651);
static uint64_t digest=UINT64_C(1469598103934665603);
static unsigned rows;
static uint32_t next_rand(void) { state ^= state<<13; state ^= state>>17; state ^= state<<5; return state; }
static unsigned byte(unsigned x,int fold) { return fold && x>='A' && x<='Z' ? x+'a'-'A' : x; }
static size_t oracle(const unsigned char *h,size_t n,const unsigned char *s,size_t m,int fold) {
    if (m>n) return n+1;
    for (size_t i=0;i<=n-m;i++) {
        size_t j=0;
        while (j<m && byte(h[i+j],fold)==byte(s[j],fold)) j++;
        if (j==m) return i;
    }
    return n+1;
}
static int check(const unsigned char *h,size_t n,const unsigned char *s,size_t m,int as_c) {
    for(int f=0; f<=as_c; ++f) {
        size_t k=oracle(h,n,s,m,f);
        const void *expect = k<=n ? h+k : NULL;
        const void *actual;
        if (as_c && f) actual=strcasestr((const char *)h,(const char *)s);
        else if (as_c) actual=strstr((const char *)h,(const char *)s);
        else actual=memmem(h,n,s,m);
        if (actual!=expect) return 0;
        digest=(digest^k)*UINT64_C(1099511628211);
        ++rows;
    }
    return 1;
}
int main(void) {
    if (sysconf(_SC_PAGESIZE)!=4096) return 90;
    unsigned char *h0=mmap(0,12288,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    unsigned char *s0=mmap(0,12288,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(h0==MAP_FAILED || s0==MAP_FAILED || mprotect(h0+4096,4096,PROT_READ|PROT_WRITE)
       || mprotect(s0+4096,4096,PROT_READ|PROT_WRITE)) return 91;
    for (int mode=0;mode<4;mode++) for(unsigned i=0;i<1200;i++) {
        const size_t n=i%3 ? next_rand()%768u : 4095u;
        const size_t m=i%2 ? next_rand()%131u : next_rand()%19u;
        unsigned char *h=h0+8192-(n+1), *s=s0+8192-(m+1);
        for(size_t k=0;k<n;k++) h[k]=(unsigned char)(mode==0 ? next_rand()%256u : mode==1 ? (k%2 ? 'A' : 'b') : mode==2 ? 'x' : 'a'+next_rand()%6u);
        for(size_t k=0;k<m;k++) s[k]=(unsigned char)(mode==0 ? next_rand()%256u : mode==1 ? (k%2 ? 'A' : 'b') : mode==2 ? 'x' : 'A'+next_rand()%6u);
        if(m && mode>0 && i%5==0) s[m-1]=(unsigned char)'z';
        if(m<=n && i%2==0) memcpy(h+(i%4==0 ? 0 : n-m),s,m);
        if(!check(h,n,s,m,0)) return 92;
        for(size_t k=0;k<n;k++) if(h[k]==0) h[k]=1;
        for(size_t k=0;k<m;k++) if(s[k]==0) s[k]=1;
        h[n]=s[m]=0;
        if(!check(h,n,s,m,1)) return 93;
    }
    if(rows!=14400 || munmap(h0,12288) || munmap(s0,12288)) return 94;
    printf("PASS Two-Way searches: %u valid guarded results and digest %016llx\n", rows,(unsigned long long)digest);
    return 0;
}
