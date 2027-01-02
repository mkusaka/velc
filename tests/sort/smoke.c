#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

typedef int (*Compare)(const void *,const void *);
typedef int (*CompareR)(const void *,const void *,void *);
typedef void (*Sort)(void *,size_t,size_t,Compare);
typedef void (*SortR)(void *,size_t,size_t,CompareR,void *);
typedef void *(*Search)(const void *,const void *,size_t,size_t,Compare);
static unsigned long checks;
static uint64_t rng=0xb8f8bdfb53fff471;
static unsigned randn(unsigned n) {rng^=rng<<13; rng^=rng>>7; rng^=rng<<17; return (unsigned)(rng%n);}
static unsigned call_count;
static int compare(const void *x,const void *y) {
    ++call_count;
    unsigned a=*(const unsigned char *)x,b=*(const unsigned char *)y;
    return a<b?INT_MIN:a>b?INT_MAX:0;
}
static int compare_r(const void *x,const void *y,void *ctx) {
    assert(ctx && (*(int*)ctx==1 || *(int*)ctx==-1));
    int r=compare(x,y); if(!r)return 0;
    return (*(int*)ctx)*(r<0?-1:1);
}
#ifdef VELC_DYNAMIC
static void *bound(void *h,const char *n,const char *path) {
    void *p=dlsym(h,n); Dl_info i;
    struct stat got,want;
    assert(p && dladdr(p,&i) && !stat(i.dli_fname,&got) && !stat(path,&want));
    assert(got.st_dev==want.st_dev && got.st_ino==want.st_ino);
    return p;
}
#endif
static unsigned keyat(size_t i,size_t n,int kind) {
    switch(kind) {
    case 0: return randn(256);
    case 1: return (unsigned)(i%247);
    case 2: return (unsigned)((n-i)%247);
    case 3: return 128;
    case 4: return randn(3);
    default: return (unsigned)((i<n/2?i:n-i)%253);
    }
}
struct lane { int *ptr; unsigned int cookie; unsigned short tag; };
static int addr_key(const void *a, const void *b) {
    const struct lane *x=a,*y=b;
    return (*x->ptr>*y->ptr)-(*x->ptr<*y->ptr);
}
int main(int argc,char **argv) {
    Sort sort=qsort; SortR sort_r=qsort_r; Search find=bsearch;
#ifdef VELC_DYNAMIC
    if(argc==2) {
        void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
        if(!h){fprintf(stderr,"%s\n",dlerror());return 3;}
        sort=(Sort)bound(h,"qsort",argv[1]);sort_r=(SortR)bound(h,"qsort_r",argv[1]);find=(Search)bound(h,"bsearch",argv[1]);
        assert(!dlsym(h,"__qsort_r"));
    }
#else
    (void)argc; (void)argv;
#endif
    Sort volatile noop_sort=sort;
    SortR volatile noop_sort_r=sort_r;
    Search volatile noop_find=find;
    noop_sort(NULL,0,SIZE_MAX,NULL);
    noop_sort_r(NULL,SIZE_MAX,0,NULL,NULL);
    assert(!noop_find(NULL,NULL,0,SIZE_MAX,NULL));
    unsigned char self[]={1,2,3,4};
    assert(find(self+2,self,4,1,compare)==self+2);
    checks+=4;
    long page=sysconf(_SC_PAGESIZE); assert(page>=4096);
    unsigned char *area=mmap(0,(size_t)page*5,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    assert(area!=MAP_FAILED);
    assert(!mprotect(area+page,(size_t)page*3,PROT_READ|PROT_WRITE));
    unsigned char *start=area+page,*end=area+page*4;
    static const size_t sizes[]={1,2,3,5,8,9,16,17,31,47,64,127};
    static const size_t lengths[]={0,1,2,3,5,8,11,12,13,15,23,24,25,31,39,100,127,129,257,503};
    static unsigned char before[16384];
    for(size_t wi=0;wi<sizeof sizes/sizeof sizes[0];++wi) for(size_t ni=0;ni<sizeof lengths/sizeof lengths[0];++ni) {
        size_t w=sizes[wi],n=lengths[ni];if(n*w>(size_t)(3*page-32))continue;
        for(int place=0;place<4;++place) for(int kind=0;kind<6;++kind) for(int dir=-1;dir<=1;dir++) {
            unsigned char *b=place==0?start:place==1?end-w*n:place==2?start+13:end-w*n-11;
            memset(start,0x8e,(size_t)(end-start));
            for(size_t i=0;i<n;++i){
                unsigned key=keyat(i,n,kind);
                unsigned char *el=b+i*w;
                el[0]=(unsigned char)key;
                for(size_t j=1;j<w;j++)el[j]=(unsigned char)randn(256);
            }
            memcpy(before,b,n*w);
            call_count=0;
            if(dir==0)sort(b,n,w,compare);else sort_r(b,n,w,compare_r,&dir);
            if(n<=1)assert(call_count==0);
            else assert(call_count<=20*n*16);
            unsigned char used[503]={0};
            for(size_t i=0;i<n;++i){
                if(i) assert(dir<0?b[(i-1)*w]>=b[i*w]:b[(i-1)*w]<=b[i*w]);
                size_t k=0;while(k<n&&(used[k]||memcmp(b+i*w,before+k*w,w))) ++k;
                assert(k<n);used[k]=1;++checks;
            }
            if(b>start)assert(b[-1]==0x8e);
            if(b+n*w<end)assert(b[n*w]==0x8e);
            for(unsigned query=0;query<256;query+=13){
                unsigned char key=(unsigned char)query;
                int any=0;
                for(size_t i=0;i<n;++i)if(b[i*w]==key)any=1;
                if(dir<0)continue;
                unsigned char *r=find(&key,b,n,w,compare);
                assert((r!=0)==any);
                if(r)assert(r>=b&&r<b+n*w&&((size_t)(r-b)%w)==0&&*r==key);
                ++checks;
            }
        }
    }
    int keys[257];
    struct lane lanes[257];
    for(unsigned k=0;k<257;k++){
        keys[k]=(int)((k*211)%257);
        lanes[k].ptr=&keys[k];
        lanes[k].cookie=k^0x0479aa21;
        lanes[k].tag=(unsigned short)(k*5);
    }
    sort(lanes,257,sizeof *lanes,addr_key);
    for(unsigned k=0;k<257;k++){
        size_t i=(size_t)(lanes[k].ptr-keys);
        assert(i<257&&*lanes[k].ptr==(int)k);
        assert(lanes[k].cookie==(i^0x0479aa21)&&lanes[k].tag==5*i);
        ++checks;
    }
    munmap(area,(size_t)page*5);
    printf("qsort and bsearch: %lu sorted-record and queried-key checks\n",checks);
    return 0;
}
