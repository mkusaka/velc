#define _GNU_SOURCE
#include <arpa/nameser.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static uint64_t state=0xe43a2b5089ac196du;
static uint64_t next(void) {
    state^=state<<13;
    state^=state>>7;
    return state^=state<<17;
}
int main(void) {
    size_t page=(size_t)sysconf(_SC_PAGESIZE);
    unsigned char *mem=mmap(0,3*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED||mprotect(mem+page,page,PROT_READ|PROT_WRITE))return 1;
    unsigned char *after=mem+2*page;
    for(uint32_t i=0;i<131072u;i++){
        unsigned char *p=after-2;
        unsigned x=(i&65535u)|(i<65536u?0:0x91bd0000u);
        p[-1]=171;
        errno=97;
        ns_put16(x,p);
        if(p[-1]!=171||p[0]!=(unsigned char)(x>>8)||p[1]!=(unsigned char)x||
           ns_get16(p)!=(i&65535u)||errno!=97||fwrite(p,2,1,stdout)!=1)return 2;
    }
    for(uint32_t i=0;i<65536u;i++){
        unsigned char *p=(i&1u)?after-4:after-5;
        unsigned long x=next();
        p[-1]=173;
        if(!(i&1u))p[4]=79;
        errno=98;
        ns_put32(x,p);
        if(p[-1]!=173||(!(i&1u)&&p[4]!=79)||ns_get32(p)!=(x&0xfffffffful)||errno!=98)return 3;
        for(unsigned j=0;j<4;j++)if(p[j]!=(unsigned char)(x>>(24-8*j)))return 4;
        if(fwrite(p,4,1,stdout)!=1)return 5;
    }
    return munmap(mem,3*page)!=0;
}
