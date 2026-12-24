#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <unistd.h>

_Static_assert(sizeof(sa_family_t)==2 && sizeof(socklen_t)==4 && sizeof(struct sockaddr)==16, "socket ABI");
_Static_assert(sizeof(struct sockaddr_in)==16 && offsetof(struct sockaddr_in,sin_port)==2
    && offsetof(struct sockaddr_in,sin_addr)==4, "IPv4 address ABI");
_Static_assert(sizeof(struct sockaddr_in6)==28 && offsetof(struct sockaddr_in6,sin6_port)==2
    && offsetof(struct sockaddr_in6,sin6_flowinfo)==4 && offsetof(struct sockaddr_in6,sin6_addr)==8
    && offsetof(struct sockaddr_in6,sin6_scope_id)==24, "IPv6 address ABI");
_Static_assert(sizeof(struct sockaddr_storage)==128 && _Alignof(struct sockaddr_storage)==8, "socket storage ABI");

static uint32_t state=0xbeef20a1;
static uint32_t rng(void) { state=state*1664525u+1013904223u; return state; }
static uint64_t digest=UINT64_C(14695981039346656037);
static void mix(int n) { digest=(digest^(uint8_t)n)*UINT64_C(1099511628211); }
static void mixes(const void *p,size_t n) {
    const unsigned char *a=p;
    for(size_t i=0;i<n;i++) mix(a[i]);
}
static int address_cases(void) {
    static const struct { int af; const char *in,*out; } v[]={
      {AF_INET,"0.0.0.0","0.0.0.0"}, {AF_INET,"255.255.255.255","255.255.255.255"},
      {AF_INET,"192.0.2.1","192.0.2.1"}, {AF_INET,"010.1.2.3",NULL}, {AF_INET,"1.2.3.",NULL},
      {AF_INET,"1.2.3.256",NULL}, {AF_INET,"1.2.3.4x",NULL}, {AF_INET,"1.2.3.4.",NULL},
      {AF_INET,"+1.2.3.4",NULL}, {AF_INET,"1.2.3",NULL}, {AF_INET,"",NULL},
      {AF_INET6,"::","::"}, {AF_INET6,"::1","::1"},
      {AF_INET6,"2001:0DB8:0:0:0000:0000:1428:57ab","2001:db8::1428:57ab"},
      {AF_INET6,"1:0:0:2:0:0:3:4","1::2:0:0:3:4"},
      {AF_INET6,"0:0:1:2:0:0:3:4","::1:2:0:0:3:4"},
      {AF_INET6,"ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff","ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"},
      {AF_INET6,"::ffff:192.0.2.1","::ffff:192.0.2.1"}, {AF_INET6,"0:0:0:0:0:ffff:c000:201","::ffff:192.0.2.1"},
      {AF_INET6,"::192.0.2.1","::c000:201"}, {AF_INET6,"2001:db8::192.0.2.1","2001:db8::c000:201"},
      {AF_INET6,"1:2:3:4:5:6:192.0.2.1","1:2:3:4:5:6:c000:201"},
      {AF_INET6,"ffff:0:0:1:0:0:0:0","ffff:0:0:1::"},
      {AF_INET6,"1::2::3",NULL}, {AF_INET6,":::1",NULL}, {AF_INET6,"1:2:3:4:5:6:7",NULL},
      {AF_INET6,"1:2:3:4:5:6:7:8:",NULL}, {AF_INET6,"1:2:3:4:5:6:7:8::",NULL},
      {AF_INET6,"1:2:3:4:5:6:7:8:9",NULL}, {AF_INET6,"1:2:3:4:5:6::192.0.2.1",NULL},
      {AF_INET6,"::ffff:192.0.02.1",NULL}, {AF_INET6,"::ffff:192.0.2.256",NULL},
      {AF_INET6,"fe80::1%lo",NULL}, {AF_INET6,"[::1]",NULL}, {AF_INET6,":1",NULL},
    };
    for(size_t i=0;i<sizeof v/sizeof v[0];i++) {
        unsigned char a[18], b[16]={0}; char text[46];
        memset(a,0xa5,sizeof a);
        errno=148;
        int ok=inet_pton(v[i].af,v[i].in,a+1);
        if(ok!=(v[i].out!=NULL)||errno!=148||a[0]!=0xa5||a[17]!=0xa5||
            (v[i].af==AF_INET&&a[5]!=0xa5)) return 70;
        if(!ok) mixes(a+1,v[i].af==AF_INET?4:16);
        if(ok) {
            if(inet_ntop(v[i].af,a+1,text,sizeof text)!=text||strcmp(text,v[i].out)||
                inet_pton(v[i].af,text,b)!=1||memcmp(a+1,b,v[i].af==AF_INET?4:16)) return 71;
            mixes(text,strlen(text)+1);
        }
    }
    unsigned char a[16]={192,0,2,1};
    char text[46]; memset(text,0x5d,sizeof text);
    if(inet_ntop(AF_INET,a,text,3)||errno!=ENOSPC||memcmp(text,"19",3)||text[3]!=0x5d) return 72;
    memset(text,0x5d,sizeof text);
    if(inet_pton(AF_INET6,"ffff::1234",a)!=1||inet_ntop(AF_INET6,a,text,3)||
       errno!=ENOSPC||text[0]!=0x5d||text[2]!=0x5d) return 73;
    if(inet_pton(99,"1.2.3.4",a)!=-1||errno!=EAFNOSUPPORT||
       inet_ntop(99,a,text,sizeof text)||errno!=EAFNOSUPPORT) return 74;
    for(size_t i=0;i<10000;i++) {
        unsigned char b[16];
        uint32_t x=rng(), y=rng();
        if(ntohl(htonl(x))!=x||ntohs(htons((uint16_t)y))!=(uint16_t)y||
           htonl(0x01020304u)!=0x04030201u||htons(0x1234)!=0x3412) return 75;
        for(size_t j=0;j<16;j+=2) {
            uint32_t t=rng();
            if(t%7<4) a[j]=a[j+1]=0;
            else { a[j]=(uint8_t)(t>>8); a[j+1]=(uint8_t)(t>>24); }
        }
        if(i%16==0) { memset(a,0,10);a[10]=a[11]=255; }
        if(!inet_ntop(AF_INET6,a,text,sizeof text)||inet_pton(AF_INET6,text,b)!=1||memcmp(a,b,16)) return 76;
        const size_t sixlen=strlen(text);
        mixes(text,sixlen+1);
        text[rng()%sixlen]=":.0123fg"[rng()%8];
        memset(b,0xa6,sizeof b);
        int mutated=inet_pton(AF_INET6,text,b);
        mix(mutated);
        mixes(b,16);
        if(!inet_ntop(AF_INET,a,text,sizeof text)||inet_pton(AF_INET,text,b)!=1||memcmp(a,b,4)) return 77;
        mixes(text,strlen(text)+1);
        static const char glyph[]="0123456789abcdefABCDEF:./xgh-";
        for(size_t j=0,k=(rng()%40);j<=k;j++) text[j]=j==k?0:glyph[rng()%(sizeof glyph-1)];
        memset(b,0xa7,sizeof b);
        int rr=inet_pton(AF_INET6,text,b);
        mix(rr);
        mixes(b,16);
    }
    return 0;
}

static int guarded_address(void) {
    unsigned char *a=mmap(NULL,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    unsigned char *b=mmap(NULL,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(a==MAP_FAILED||b==MAP_FAILED||mprotect(a+4096,4096,PROT_NONE)||mprotect(b+4096,4096,PROT_NONE)) return 78;
    unsigned char *data=a+4096-16; char *text=(char *)b+4096-40;
    if(inet_pton(AF_INET6,"ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",data)!=1||
        inet_ntop(AF_INET6,data,text,40)!=text||strlen(text)!=39) return 79;
    text=(char *)b+4096-16; data=a+4096-4;
    memcpy(text,"255.255.255.255",16);
    if(inet_pton(AF_INET,text,data)!=1||data[3]!=255||
        inet_ntop(AF_INET,data,text,16)!=text||strcmp(text,"255.255.255.255")) return 80;
    if(munmap(a,8192)||munmap(b,8192)) return 81;
    return 0;
}

static int local_pair(void) {
    int sp[2], val=0; socklen_t len=sizeof val;
    if(socketpair(AF_UNIX,SOCK_STREAM|SOCK_CLOEXEC|SOCK_NONBLOCK,0,sp)||
        !(fcntl(sp[0],F_GETFD)&FD_CLOEXEC)||!(fcntl(sp[1],F_GETFL)&O_NONBLOCK)||
        getsockopt(sp[0],SOL_SOCKET,SO_TYPE,&val,&len)||len!=sizeof val||val!=SOCK_STREAM) return 82;
    char x=0;
    if(recv(sp[1],&x,1,0)!=-1||errno!=EAGAIN||
       send(sp[0],"x",1,0)!=1||recv(sp[1],&x,1,0)!=1||x!='x'||
       shutdown(sp[0],SHUT_WR)||recv(sp[1],&x,1,0)!=0||close(sp[0])||close(sp[1])) return 83;
    return 0;
}
static int local_stream(int family) {
    union { struct sockaddr in; struct sockaddr_in v4; struct sockaddr_in6 v6; } addr;
    memset(&addr,0,sizeof addr);
    socklen_t len;
    if(family==AF_INET) {
        addr.v4.sin_family=AF_INET;
        if(inet_pton(AF_INET,"127.0.0.1",&addr.v4.sin_addr)!=1) return 84;
        len=sizeof addr.v4;
    } else {
        addr.v6.sin6_family=AF_INET6;
        if(inet_pton(AF_INET6,"::1",&addr.v6.sin6_addr)!=1) return 85;
        len=sizeof addr.v6;
    }
    const int listener=socket(family,SOCK_STREAM|SOCK_CLOEXEC,0);
    if(listener<0) return 86;
    int on=1;
    if(setsockopt(listener,SOL_SOCKET,SO_REUSEADDR,&on,sizeof on)||
       bind(listener,&addr.in,len)||listen(listener,2)) return 87;
    socklen_t actual=sizeof addr;
    if(getsockname(listener,&addr.in,&actual)||actual!=len||addr.in.sa_family!=family) return 88;
    const int client=socket(family,SOCK_STREAM,0);
    if(client<0||connect(client,&addr.in,len)) return 89;
    struct sockaddr_storage peer;
    actual=sizeof peer;
    const int server=accept4(listener,(struct sockaddr *)&peer,&actual,SOCK_NONBLOCK|SOCK_CLOEXEC);
    if(server<0||actual!=len||peer.ss_family!=family||
       !(fcntl(server,F_GETFD)&FD_CLOEXEC)||!(fcntl(server,F_GETFL)&O_NONBLOCK)) return 90;
    actual=sizeof peer;
    if(getpeername(client,(struct sockaddr *)&peer,&actual)||actual!=len||peer.ss_family!=family) return 91;
    char b[2]={0};
    if(send(client,"y",1,0)!=1||recv(server,b,sizeof b,0)!=1||b[0]!='y'||
       close(server)||close(client)||close(listener)) return 92;
    return 0;
}
static int local_udp(void) {
    struct sockaddr_in addr={.sin_family=AF_INET};
    if(inet_pton(AF_INET,"127.0.0.1",&addr.sin_addr)!=1) return 93;
    int server=socket(AF_INET,SOCK_DGRAM,0), client=socket(AF_INET,SOCK_DGRAM,0);
    socklen_t n=sizeof addr;
    if(server<0||client<0||bind(server,(struct sockaddr *)&addr,n)||
       getsockname(server,(struct sockaddr *)&addr,&n)||n!=sizeof addr) return 94;
    struct sockaddr_in src;
    n=sizeof src; char c=0;
    if(sendto(client,"z",1,0,(struct sockaddr *)&addr,sizeof addr)!=1||
       recvfrom(server,&c,1,0,(struct sockaddr *)&src,&n)!=1||c!='z'||n!=sizeof src||
       src.sin_family!=AF_INET||close(client)||close(server)) return 95;
    errno=0;
    if(accept4(-1,NULL,NULL,SOCK_CLOEXEC)!=-1||errno!=EBADF) return 96;
    return 0;
}
int main(void) {
    int r=address_cases();
    if(r) return r;
    r=guarded_address();
    if(r) return r;
    r=local_pair();
    if(r) return r;
    r=local_stream(AF_INET);
    if(r) return r;
    r=local_stream(AF_INET6);
    if(r) return r;
    r=local_udp();
    if(r) return r;
    char h[17]; static const char hex[]="0123456789abcdef";
    for(unsigned i=0;i<16;i++)h[i]=hex[(digest>>(60-i*4))&15];
    h[16]='\n';
    static const char msg[]="socketpair/IPv4 TCP/IPv6 TCP/IPv4 UDP, guard windows and address digest: ";
    if(write(1,msg,sizeof msg-1)!=(ssize_t)(sizeof msg-1)||write(1,h,17)!=17) return 97;
    return 29;
}
