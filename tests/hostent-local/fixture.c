#define _GNU_SOURCE 1
#include <errno.h>
#include <inttypes.h>
#include <netdb.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>

#define C(p) do { if(!(p)){fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno);_Exit(94);} } while(0)
_Static_assert(sizeof(struct hostent)==32&&offsetof(struct hostent,h_addr_list)==24,"Linux x86-64 hostent");
const char *fixture_hosts;
int fixture_open_failure;
extern int no_network(void);
extern int adapter(const char*,int,struct hostent*,char*,size_t,struct hostent**,int*);
static uint64_t hash=UINT64_C(0xcbf29ce484222325);
static unsigned count;

static void record(uint64_t x){hash^=x;hash*=UINT64_C(1099511628211);}
static void store_pointer(unsigned char *image,size_t offset,const void *target)
{
    memcpy(image+offset,&target,sizeof(target));
}
static void success(const char *name,const char *canon,int af,const unsigned char *addresses,size_t n)
{
    const size_t w=af==AF_INET6?16:4;
    const size_t name_len=strlen(name)+1,canon_len=strlen(canon)+1;
    const int alias=strcmp(name,canon)!=0;
    for(size_t offset=0;offset<8;++offset){
      for(size_t cap=0;cap<32+(n+1)*(8+w)+name_len+canon_len+12;++cap){
        _Alignas(8) unsigned char buf[1408],want[1408]; memset(buf,0xa5,sizeof(buf));memset(want,0xa5,sizeof(want));
        struct hostent h={.h_name=(char*)buf,.h_aliases=(char**)buf,.h_addrtype=-79,.h_length=-89,.h_addr_list=(char**)buf};
        struct hostent *out=&h;int err=345;
        char *p=(char*)buf+offset;
        const size_t pad=(size_t)(-(uintptr_t)p)&7;
        const size_t need=pad+32+(n+1)*(8+w)+name_len+canon_len;
        errno=76;
        int r=adapter(name,af,&h,p,cap,&out,&err);
        C(h.h_addrtype==af&&h.h_length==(int)w&&err==345);
        if(cap<need){
            C(r==ERANGE&&!out&&h.h_name==(char*)buf&&h.h_aliases==(char**)buf&&h.h_addr_list==(char**)buf);
            C(!memcmp(want,buf,sizeof(want)));
        }else{
            C(r==0&&out==&h);
            const size_t a=offset+pad,list=a+24,data=list+8*(n+1),cn=data+n*w,nn=cn+canon_len;
            C(h.h_aliases==(char**)(buf+a)&&h.h_addr_list==(char**)(buf+list)&&h.h_name==(char*)(buf+cn));
            store_pointer(want,a,buf+cn);
            store_pointer(want,a+8,alias?buf+nn:NULL);
            store_pointer(want,a+16,NULL);
            for(size_t i=0;i<n;++i){
                store_pointer(want,list+8*i,buf+data+i*w);
                memcpy(want+data+i*w,addresses+i*w,w);
            }
            store_pointer(want,list+8*n,NULL);
            memcpy(want+cn,canon,canon_len);
            if(alias)memcpy(want+nn,name,name_len);
            C(!memcmp(want,buf,sizeof(want)));
            record((uint64_t)(cn-offset));record((uint64_t)(alias?nn-offset:0));
        }
        ++count;record((uint64_t)r);record(cap);
      }
    }
}
static void fail(const char *s,int family,int want,int herr,int out_errno)
{
    char buf[64],before[64];memset(buf,'x',sizeof(buf));memcpy(before,buf,sizeof(buf));
    struct hostent h={.h_name=buf,.h_aliases=(char**)buf,.h_addrtype=-79,.h_length=-89,.h_addr_list=(char**)buf};
    struct hostent *out=&h;int err=345;errno=76;
    int rc=adapter(s,family,&h,buf,sizeof(buf),&out,&err);
    C(rc==want&&out==NULL&&err==herr&&(out_errno<0||errno==out_errno));
    C(h.h_name==buf&&h.h_aliases==(char**)buf&&h.h_addrtype==-79&&h.h_length==-89&&h.h_addr_list==(char**)buf);
    C(!memcmp(buf,before,sizeof(buf)));++count;record((uint64_t)rc);record((uint64_t)err);
}
int main(int argc,char **argv)
{
    if(argc!=2&&argc!=3)return 92;
    fixture_hosts=argv[1];
    if(!no_network()){puts("private no-socket guard denied; not executed");return 77;}
    static const unsigned char ip4[]={127,0,0,1};
    static const unsigned char ip6[16]={[0]=0x20,[1]=1,[2]=0x0d,[3]=0xb8,[15]=3};
    static const unsigned char hosts4[]={192,0,2,10,192,0,2,20};
    if(argc==3){
        // The hidden candidate's explicit NULL source never selects the
        // normal public getaddrinfo hosts path or a DNS backend.
        fixture_hosts=NULL;
        success("127.0.0.1","127.0.0.1",AF_INET,ip4,1);
        fail("alias.fixture",AF_INET,EBADMSG,NO_RECOVERY,-1);
        puts("hidden NULL source is numeric-only; no ambient lookup");
        return 0;
    }
    success("127.0.0.1","127.0.0.1",AF_INET,ip4,1);
    success("0x7f.1","0x7f.1",AF_INET,ip4,1);
    success("2001:db8::3","2001:db8::3",AF_INET6,ip6,1);
    success("primary.fixture","primary.fixture",AF_INET,hosts4,2);
    success("alias.fixture","primary.fixture",AF_INET,hosts4,2);
    success("v6alias.fixture","v6.fixture",AF_INET6,ip6,1);
    unsigned char many[48*4];
    for(unsigned i=0;i<48;++i){
        many[4*i]=192;many[4*i+1]=0;many[4*i+2]=2;many[4*i+3]=(unsigned char)(50+i);
    }
    success("manyalias.fixture","many.fixture",AF_INET,many,48);
    fail("",AF_INET,0,HOST_NOT_FOUND,-1);
    fail("2001:db8::3",AF_INET,0,NO_DATA,-1);
    fail("127.0.0.1",AF_INET6,0,NO_DATA,-1);
    fixture_open_failure=1;
    fail("alias.fixture",AF_INET,EIO,NO_RECOVERY,EIO);
    printf("hidden local hostent: %u comparisons, digest=%016" PRIx64 "\n",count,hash);
    return 0;
}
