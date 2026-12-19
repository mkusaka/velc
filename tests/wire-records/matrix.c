#define _GNU_SOURCE
#include <arpa/nameser.h>
#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

_Static_assert(sizeof(ns_msg)==80 && offsetof(ns_msg,_sections)==32 && offsetof(ns_msg,_msg_ptr)==72,"ns_msg LP64");
_Static_assert(sizeof(ns_rr)==1048 && offsetof(ns_rr,type)==1026 && offsetof(ns_rr,ttl)==1032 && offsetof(ns_rr,rdata)==1040,"ns_rr LP64");
struct packet {unsigned char data[512];size_t n;size_t off[4][5];};
static unsigned row;
static void check(int ok){if(!ok){fprintf(stderr,"wire-record row %u failed\n",row);exit(71);}}
static void octet(struct packet *p,unsigned x){check(p->n<512);p->data[p->n++]=(unsigned char)x;}
static void w16(struct packet *p,unsigned x){octet(p,x>>8);octet(p,x);}
static void w32(struct packet *p,uint32_t x){w16(p,x>>16);w16(p,x);}
static void name(struct packet *p,unsigned form){
    const unsigned char full[]={5,'a','l','p','h','a',4,'t','e','s','t',0};
    if(!form){for(size_t j=0;j<sizeof full;j++)octet(p,full[j]);}
    else if(form==1){octet(p,0xc0);octet(p,12);}
    else octet(p,0);
}
static void build(struct packet *p,const unsigned *counts,unsigned seed){
    memset(p,0,sizeof *p);
    w16(p,0x1000+seed);w16(p,0x8180|(seed&15));
    for(unsigned i=0;i<4;i++)w16(p,counts[i]);
    for(unsigned i=0;i<4;i++){
        for(unsigned j=0;j<counts[i];j++){
            size_t start=p->n;p->off[i][j]=start;
            name(p,start==12?0:(seed+i+j)%3);
            w16(p,1+((seed+j)%2)*27);w16(p,1);
            if(i){
                unsigned l=(seed+i+j)%8;
                w32(p,UINT32_C(0xfeedbe00)+seed+i+j);w16(p,l);
                for(unsigned k=0;k<l;k++)octet(p,seed+i+j+k);
            }
        }
        p->off[i][counts[i]]=p->n;
    }
}
static long relative(const unsigned char *base,const unsigned char *p){return p?(long)(p-base):-1;}
static void state(const ns_msg *h,const unsigned char *base){
    printf("%u:%d:%ld ",(unsigned)h->_sect,h->_rrnum,relative(base,h->_msg_ptr));
}
static void resolved(ns_msg *h,const struct packet *p,ns_sect s,int index,int expected){
    ns_rr rr;memset(&rr,0x96,sizeof rr);errno=73;
    int rv=ns_parserr(h,s,index,&rr);
    check((rv==0)==(expected>=0));
    if(rv==0){
        check(errno==73 && h->_rrnum==expected+1);
        check(relative(p->data,h->_msg_ptr)==(long)p->off[s][expected+1]);
        check(ns_rr_class(rr)==ns_c_in);
        check(strcmp(ns_rr_name(rr),"alpha.test")==0 || strcmp(ns_rr_name(rr),".")==0);
        printf("%s:%u:%u:%u:%u:%ld:",ns_rr_name(rr),(unsigned)ns_rr_type(rr), (unsigned)ns_rr_class(rr),
               ns_rr_ttl(rr),(unsigned)ns_rr_rdlen(rr),relative(p->data,ns_rr_rdata(rr)));
        for(unsigned i=0;i<ns_rr_rdlen(rr);i++)printf("%02x",ns_rr_rdata(rr)[i]);
    }else check(errno==ENODEV);
    printf("/%d/%d ",rv,errno);state(h,p->data);puts("");row++;
}
int main(void){
    long page=sysconf(_SC_PAGESIZE);check(page>=4096);
    unsigned char *guard=mmap(NULL,page*2,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    check(guard!=MAP_FAILED && !mprotect(guard,page,PROT_READ|PROT_WRITE));
    for(unsigned seed=0;seed<96;seed++){
        unsigned n[4]={2,4,2,1};
        if(seed%7==1)n[2]=0;
        if(seed%7==2)n[3]=0;
        if(seed%7==4)n[0]=n[1]=n[2]=n[3]=0;
        struct packet p;build(&p,n,seed);
        ns_msg h; memset(&h,0,sizeof h);
        errno=73;check(!ns_initparse(p.data,(int)p.n,&h) && errno==73);
        check(ns_msg_id(h)==(int)(0x1000+seed) && ns_msg_size(h)==(ptrdiff_t)p.n
            && ns_msg_base(h)==p.data && ns_msg_end(h)==p.data+p.n);
        check(h._sect==ns_s_max && h._rrnum==-1 && h._msg_ptr==NULL);
        printf("h%u ",ns_msg_id(h));
        for(int f=0;f<16;f++)printf("%x:%x:%x ",_ns_flagdata[f].mask,_ns_flagdata[f].shift,ns_msg_getflag(h,f));
        puts("");row++;
        for(unsigned i=0;i<4;i++){
            check(ns_msg_count(h,i)==(int)n[i]);
            check(h._sections[i]==(n[i]?p.data+p.off[i][0]:NULL));
            for(unsigned k=0;k<=n[i];k++){
                for(unsigned end=k;end<=n[i];end++){
                    errno=73;
                    int delta=ns_skiprr(p.data+p.off[i][k],p.data+p.n,(ns_sect)i,(int)(end-k));
                    check(delta==(int)(p.off[i][end]-p.off[i][k]) && errno==73);
                    printf("s%u:%u:%u:%d\n",i,k,end,delta);row++;
                }
            }
            resolved(&h,&p,(ns_sect)i,-1,n[i]?0:-1);
            if(n[i]>1){
                resolved(&h,&p,(ns_sect)i,(int)n[i]-1,(int)n[i]-1);
                resolved(&h,&p,(ns_sect)i,-1,-1);
                resolved(&h,&p,(ns_sect)i,0,0);
                resolved(&h,&p,(ns_sect)i,-1,1);
            }
            resolved(&h,&p,(ns_sect)i,(int)n[i],-1);
        }
        resolved(&h,&p,ns_s_max,0,-1);
        for(size_t k=0;k<p.n;k++){
            ns_msg part;memset(&part,0,sizeof part);errno=73;
            unsigned char *end=guard+page;
            unsigned char *bounded=end-k;
            memcpy(bounded,p.data,k);
            int rv=ns_initparse(bounded,(int)k,&part);
            check(rv==-1 && errno==EMSGSIZE);
            printf("short:%zu:%d",k,errno);
            if(k>=12)for(unsigned i=0;i<4;i++)printf(":%ld",relative(bounded,part._sections[i]));
            puts("");row++;
        }
    }
    check(!munmap(guard,page*2));
    printf("rows=%u\n",row);
    return 0;
}
