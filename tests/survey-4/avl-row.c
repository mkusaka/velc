#define _GNU_SOURCE
#include <assert.h>
#include <inttypes.h>
#include <search.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t stamp(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
static int compare(const void *a,const void *b)
{
    int x=*(const int *)a,y=*(const int *)b;
    return (x>y)-(x<y);
}
static int timed;
#define RUN(tag,n,action,ok) do { \
    action; assert(ok); \
    if(timed) { uint64_t start=stamp(); for(unsigned i_=0;i_<(n);i_++){action;} \
        printf("%s %" PRIu64 " %u\n",tag,stamp()-start,(unsigned)(n)); } \
    else puts(tag); \
} while(0)
static int keys[128];
static void *create(unsigned stride)
{
    void *root=NULL;
    for(unsigned i=0;i<128;i++) assert(tsearch(&keys[(i*stride)%128],&root,compare));
    return root;
}
int main(int argc,char **argv)
{
    timed=argc==2&&!strcmp(argv[1],"time");
    for(int i=0;i<128;i++)keys[i]=2*i;
    void *root=create(73),*r;
    int k=5000;
    RUN("tsearch/edge-insert-delete",16384,assert(tsearch(&k,&root,compare)); r=tdelete(&k,&root,compare),r&&!tfind(&k,&root,compare));
    k=115;
    RUN("tsearch/mid-insert-delete",16384,assert(tsearch(&k,&root,compare)); r=tdelete(&k,&root,compare),r&&!tfind(&k,&root,compare));
    RUN("tfind/existing",32768,r=tfind(&keys[72],&root,compare),r&&*(int **)r==&keys[72]);
    RUN("tsearch/existing",32768,r=tsearch(&keys[72],&root,compare),r&&*(int **)r==&keys[72]);
    RUN("tdelete/absent",32768,r=tdelete(&k,&root,compare),!r);
    tdestroy(root,NULL);
    RUN("tsearch/build-128-sorted",128,root=create(1); tdestroy(root,NULL),1);
    RUN("tsearch/build-128-permuted",128,root=create(73); tdestroy(root,NULL),1);
}
