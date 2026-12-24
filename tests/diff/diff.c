#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

typedef void *(*copy_t)(void *, const void *, size_t);
typedef void *(*fill_t)(void *, int, size_t);
typedef int (*cmp_t)(const void *, const void *, size_t);
static size_t pz, n_case, dap, sap;
static const char *op;
static unsigned long copy_count, move_count, fill_count, cmp_count;

static void fail(const char *why) {
    fprintf(stderr, "%s: %s case=%zu dstOff=%zu srcOff=%zu\n",
        op ? op : "setup", why, n_case, dap, sap);
    exit(1);
}

static unsigned char *guarded(void) {
    unsigned char *p = mmap(NULL, 3 * pz, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED || mprotect(p+pz, pz, PROT_READ|PROT_WRITE)) fail("guarded mmap");
    return p + pz;
}

static void *own(void *h, const char *name, const struct stat *want) {
    dlerror();
    void *p = dlsym(h, name);
    const char *err = dlerror();
    Dl_info dinfo;
    struct stat actual;
    if (err || !p || !dladdr(p,&dinfo) || !dinfo.dli_fname ||
        stat(dinfo.dli_fname,&actual) || want->st_ino!=actual.st_ino || want->st_dev!=actual.st_dev) {
        fprintf(stderr,"operational check: missing symbol or wrong owner: %s\n", name);
        exit(1);
    }
    return p;
}

static unsigned char a_byte(size_t i) {
    uint32_t x = (uint32_t)i;
    x ^= x>>16; x *= UINT32_C(0x7feb352d); x ^= x>>15; x *= UINT32_C(0x846ca68b); x ^= x>>16;
    return (unsigned char)x;
}

static size_t offset(size_t n, size_t where) {
    return where == 0 ? 0 : where == 1 ? pz-n : where;
}

static void memory(copy_t cpy, copy_t mov, fill_t fill, cmp_t compare, int exact_out) {
    unsigned char *a=guarded(), *b=guarded();
    static const size_t sizes[] = {
        0,1,2,3,4,5,7,8,9,15,16,17,23,24,25,31,32,33,47,48,49,63,64,65,79,80,81,95,96,97,
        111,112,113,127,128,129,191,192,193,255,256,257,511,512,513,1023,1024,1025,2047,2048,2049
    };
    static const size_t places[] = {0,1,2,3,7,8,15,16,17,31,32,33,63,64,65};
    static const size_t distance[] = {0,1,2,3,7,8,15,16,17,31,32,33,63,64,65,127,128,129};
    static const int values[] = {0,1,0x7f,0x80,0xff,-1,0x12345,INT_MIN,INT_MAX};
    enum { NS = sizeof(sizes)/sizeof(*sizes), NP = sizeof(places)/sizeof(*places) };
    const size_t points[] = { pz-2, pz-1, pz };
    for (size_t k=0;k<NS+sizeof(points)/sizeof(*points);k++) {
        size_t n=(k<NS) ? sizes[k] : points[k-NS];
        if(n>pz) continue;
        n_case=n;
        for(size_t x=0;x<NP;x++) {
            if(places[x]>1 && n+places[x]>pz) continue;
            dap=offset(n,places[x]);
            for(size_t y=0;y<NP;y++) {
                if(places[y]>1 && n+places[y]>pz) continue;
                sap=offset(n,places[y]);
                op="memcpy";
                for(size_t i=0;i<pz;i++) { a[i]=(unsigned char)0xa5; b[i]=a_byte(i); }
                if(cpy(a+dap,b+sap,n)!=a+dap) fail("incorrect return pointer");
                for(size_t i=0;i<pz;i++) {
                    unsigned char e = (i>=dap && i-dap<n) ? a_byte(sap+i-dap) : (unsigned char)0xa5;
                    if(a[i]!=e || b[i]!=a_byte(i)) fail("contents or canaries");
                }
                copy_count++;
                op="memcmp";
                for(size_t i=0;i<pz;i++) { a[i]=(unsigned char)0xa5; b[i]=(unsigned char)0x5a; }
                for(size_t i=0;i<n;i++) a[dap+i]=b[sap+i]=a_byte(i);
                if(compare(a+dap,b+sap,n)!=0) fail("nonzero equal result");
                cmp_count++;
                for(size_t j=0;j<6 && n;j++) {
                    size_t m = j/2==0 ? 0 : j/2==1 ? n/2 : n-1;
                    unsigned char lo=(unsigned char)((k*73+x*17+y*43+j/2*29)%255);
                    unsigned char hi=(unsigned char)(lo+1+
                        ((k*11+x*79+y*13+j/2*19)%(255u-lo)));
                    if((x+y)%7==0) { lo=0; hi=0xff; }
                    unsigned char av=(j%2)==0 ? lo : hi;
                    unsigned char bv=(j%2)==0 ? hi : lo;
                    a[dap+m]=av; b[sap+m]=bv;
                    if(m+1<n) { a[dap+m+1]=bv; b[sap+m+1]=av; }
                    int r=compare(a+dap,b+sap,n);
                    if((r>0)-(r<0)!=(av>bv)-(av<bv)) fail("first differing byte sign");
                    if(exact_out) printf("%d\n",r);
                    cmp_count++;
                    if(a[dap+m]!=av || b[sap+m]!=bv) fail("memcmp wrote input");
                    a[dap+m]=b[sap+m]=a_byte(m);
                    if(m+1<n) a[dap+m+1]=b[sap+m+1]=a_byte(m+1);
                }
                for(size_t i=0;i<pz;i++) {
                    if(a[i]!=((i>=dap && i-dap<n)?a_byte(i-dap):0xa5) ||
                       b[i]!=((i>=sap && i-sap<n)?a_byte(i-sap):0x5a)) fail("memcmp modified memory");
                }
            }
            op="memset"; sap=0;
            for(size_t j=0;j<sizeof(values)/sizeof(*values);j++) {
                for(size_t i=0;i<pz;i++) a[i]=a_byte(i);
                if(fill(a+dap,values[j],n)!=a+dap) fail("incorrect return pointer");
                for(size_t i=0;i<pz;i++) {
                    unsigned char e = (i>=dap && i-dap<n) ? (unsigned char)values[j] : a_byte(i);
                    if(a[i]!=e) fail("fill contents or canaries");
                }
                fill_count++;
            }
        }
        op="memmove";
        for(size_t j=0;j<=sizeof(distance)/sizeof(*distance);j++) {
            size_t d=(j<sizeof(distance)/sizeof(*distance)) ? distance[j] : (n ? n-1 : 0);
            if(n+d>pz) continue;
            for(size_t side=0;side<=3;side++) {
                // Exercise low-guard, high-guard, and independently misaligned starting addresses.
                size_t lo=side==0 ? 0 : side==1 ? pz-(n+d) : side==2 ? 5 : 27;
                if(lo+n+d>pz) continue;
                for(size_t right=0;right<=1;right++) {
                    dap=lo+(right?d:0); sap=lo+(right?0:d);
                    for(size_t i=0;i<pz;i++) a[i]=a_byte(i);
                    if(mov(a+dap,a+sap,n)!=a+dap) fail("incorrect return pointer");
                    for(size_t i=0;i<pz;i++) {
                        unsigned char e=(i>=dap && i-dap<n)?a_byte(sap+i-dap):a_byte(i);
                        if(a[i]!=e) fail("moved result does not match snapshot or canary");
                    }
                    move_count++;
                }
            }
        }
    }
    if(munmap(a-pz,3*pz) || munmap(b-pz,3*pz)) fail("munmap");
    fprintf(stderr,"PASS memcpy=%lu memmove=%lu memset=%lu memcmp=%lu pages=%zu\n",
        copy_count, move_count,fill_count,cmp_count,pz);
}

int main(int argc, char **argv) {
    if(argc!=3) { fprintf(stderr,"usage: diff absolute-library sign|exact|guard-negative\n"); return 2; }
    struct stat st;
    if(stat(argv[1],&st)) fail("stat library");
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if(!h) {fprintf(stderr,"dlopen: %s\n",dlerror()); return 2;}
    pz=(size_t)sysconf(_SC_PAGESIZE);
    if(pz<4096 || pz>65536) fail("unsupported page size");
    copy_t cpy=(copy_t)own(h,"memcpy",&st);
    if(!strcmp(argv[2],"guard-negative")) {
        unsigned char *a=guarded(),*b=guarded();
        (void)cpy(a,b+pz-1,1);
        return 5;  // Correctly rejected by runner (failed to trigger intentional out-of-range read).
    }
    copy_t mov=(copy_t)own(h,"memmove",&st);
    fill_t fill=(fill_t)own(h,"memset",&st);
    cmp_t cmp=(cmp_t)own(h,"memcmp",&st);
    if(strcmp(argv[2],"sign") && strcmp(argv[2],"exact")) return 2;
    memory(cpy,mov,fill,cmp,!strcmp(argv[2],"exact"));
    return dlclose(h)!=0;
}
