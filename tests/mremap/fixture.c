#define _GNU_SOURCE
#include <errno.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>

static void check(int ok,const char *what) {
    if(!ok){fprintf(stderr,"%s errno=%d\n",what,errno);exit(2);}
}
static void *allocate(size_t n,int prot) {
    void *p=mmap(NULL,n,prot,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    check(p!=MAP_FAILED,"map owned fixture");
    return p;
}
static void verify(unsigned char *p,size_t page){
    for(size_t i=0;i<page;++i)check(p[i]==(unsigned char)(i*17+21),"old prefix preserved");
}
static void init(unsigned char *p,size_t page){
    for(size_t i=0;i<page;++i)p[i]=(unsigned char)(i*17+21);
}
static void report(const char *name,void *out,int expected,int e) {
    check(out==MAP_FAILED && errno==expected,name);
    printf("%s %d\n",name,e);
}
int main(void){
    long psize=sysconf(_SC_PAGESIZE);
    check(psize>0,"page size");
    size_t page=(size_t)psize;
    unsigned char *p=allocate(page*2,PROT_READ|PROT_WRITE);
    init(p,page);
    errno=37;
    unsigned char *q=mremap(p,page*2,page,0);
    check(q==p&&errno==37,"in-place shrink");
    verify(q,page);check(munmap(q,page)==0,"unmap shrink");puts("shrink in place");

    p=allocate(page*2,PROT_NONE);
    check(mprotect(p,page,PROT_READ|PROT_WRITE)==0,"split region");
    init(p,page);
    errno=0;
    q=mremap(p,page,page*2,0);
    int e=errno;report("in-place blocked",q,ENOMEM,e);
    verify(p,page);
    errno=41;
    q=mremap(p,page,page*2,MREMAP_MAYMOVE);
    check(q!=MAP_FAILED&&q!=p&&errno==41,"maymove");
    verify(q,page);check(q[page]==0&&q[page*2-1]==0,"new zeroed bytes");
    check(!munmap(q,page*2)&&!munmap(p+page,page),"unmap moved and sentinel");
    puts("move and grow");

    p=allocate(page,PROT_READ|PROT_WRITE);
    unsigned char *owned_target=allocate(page*2,PROT_NONE);
    init(p,page);errno=39;
    q=mremap(p,page,page*2,MREMAP_FIXED|MREMAP_MAYMOVE,owned_target);
    check(q==owned_target&&errno==39,"fixed owned destination");
    verify(q,page);check(!munmap(q,page*2),"unmap fixed");
    puts("fixed owned move");

    p=allocate(page,PROT_READ|PROT_WRITE);
    init(p,page);errno=0;
    q=mremap(p,page,(size_t)PTRDIFF_MAX,0);
    e=errno;report("PTRDIFF_MAX",q,ENOMEM,e);
    q=mremap(p,page,SIZE_MAX,0);
    e=errno;report("SIZE_MAX",q,ENOMEM,e);
    q=mremap(p,page,0,0);
    e=errno;report("zero destination length",q,EINVAL,e);
    q=mremap(p+1,page,page,0);
    e=errno;report("unaligned address",q,EINVAL,e);
    q=mremap(p,page,page,MREMAP_FIXED,p);
    e=errno;report("fixed without MAYMOVE",q,EINVAL,e);
    verify(p,page);check(!munmap(p,page),"unmap invariant");
    return 0;
}
