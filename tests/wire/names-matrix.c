#define _GNU_SOURCE
#include <arpa/nameser.h>
#include <errno.h>
#include <resolv.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static uint32_t random_bits=0x20c31327u;
static unsigned step(void){
    random_bits^=random_bits<<13;random_bits^=random_bits>>17;
    return random_bits^=random_bits<<5;
}
static int row(const unsigned char *base,size_t n,size_t pos,char *end,int cap,int skip,int consumed,const char *expected){
    errno=39;
    int got_skip=dn_skipname(base+pos,base+n);
    if(got_skip!=skip || errno!=39)return 0;
    for(int wrapped=0;wrapped<=1;wrapped++){
        errno=43;
        char *d=end-cap;
        d[-1]=61;
        if(cap)memset(d,33,(size_t)cap);
        int r=wrapped?ns_name_uncompress(base,base+n,base+pos,d,(size_t)cap):
            dn_expand(base,base+n,base+pos,d,cap);
        int saved=errno;
        int fits=expected && strlen(expected)<(size_t)cap && strlen(expected)<254;
        if(r!=(fits?consumed:-1)||saved!=(!fits && wrapped?EMSGSIZE:43)||d[-1]!=61)return 0;
        if(fits && strcmp(d,expected))return 0;
        signed int v[4]={got_skip,r,saved,cap};
        if(fwrite(v,sizeof(v),1,stdout)!=1 || (cap && fwrite(d,(size_t)cap,1,stdout)!=1))return 0;
    }
    return 1;
}
static void letter_label(unsigned char *target,char *txt,unsigned n){
    *target++=(unsigned char)n;
    for(unsigned i=0;i<n;i++){
        *txt=(char)('a'+step()%26u);
        *target++=(unsigned char)*txt++;
    }
}
int main(void){
    size_t page=(size_t)sysconf(_SC_PAGESIZE);
    if(page<4096)return 1;
    unsigned char *mem=mmap(0,6*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED || mprotect(mem+page,2*page,PROT_READ|PROT_WRITE) ||
       mprotect(mem+4*page,page,PROT_READ|PROT_WRITE))return 2;
    unsigned char *in_end=mem+3*page;
    char *out_end=(char *)(mem+5*page);
    unsigned char *root=in_end-1;
    *root=0;
    if(!row(root,1,0,out_end,0,1,1,"")||!row(root,1,0,out_end,1,1,1,""))return 3;
    for(unsigned i=0;i<4096;i++){
        unsigned a=1u+step()%63u,b=1u+step()%63u,c=1u+step()%63u;
        unsigned pad=12u+step()%640u;
        size_t w=pad+(a+b+c)+7u;
        unsigned char *msg=in_end-w,*ln=msg+pad;
        char expected[200],suffix[130];
        memset(msg,0,w);
        letter_label(ln,suffix,a);
        suffix[a]='.';
        letter_label(ln+a+1,suffix+a+1,b);
        suffix[a+1+b]='\0';
        ln[a+1+b+1]=0;
        unsigned char *front=ln+a+b+3;
        letter_label(front,expected,c);
        expected[c]='.';
        strcpy(expected+c+1,suffix);
        front[c+1]=(unsigned char)(0xc0u|(pad>>8));
        front[c+2]=(unsigned char)pad;
        // Distinct capacities include exact fit, spare byte, and one byte short.
        int s=(int)strlen(expected);
        if(!row(msg,w,(size_t)(front-msg),out_end,s+1,(int)c+3,(int)c+3,expected) ||
           !row(msg,w,(size_t)(front-msg),out_end,s,(int)c+3,(int)c+3,expected) ||
           !row(msg,w,(size_t)(front-msg),out_end,s+2,(int)c+3,(int)c+3,expected) ||
           !row(msg,w,pad,out_end,(int)(a+b+2),(int)(a+b+3),(int)(a+b+3),suffix))return 4;
    }
    // Largest conventional textual name from four labels: 253 display bytes.
    unsigned char *long_name=in_end-255;
    char expected[254];
    for(unsigned i=0;i<4;i++){
        unsigned n=i==3?61u:63u;
        letter_label(long_name+64*i,expected+64*i,n);
        if(i<3)expected[64*i+63]='.';
    }
    expected[253]='\0';
    long_name[254]=0;
    if(!row(long_name,255,0,out_end,254,255,255,expected) ||
       !row(long_name,255,0,out_end,255,255,255,expected))return 5;
    return munmap(mem,6*page)!=0;
}
