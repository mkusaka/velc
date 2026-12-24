#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <netdb.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#ifndef PATH_FREE
static const char *fixture;
static unsigned calls;
static int injected;
int __real_open(const char *,int,...);
FILE *__real___fopen_rb_ca(const char *,FILE *,void *,size_t) __attribute__((weak));
static const char *allowed(const char *path) {
    ++calls;
    if (strcmp(path,"/etc/services")) {_exit(97);}
    if(injected){errno=injected;return NULL;}
    return fixture;
}
int __wrap_open(const char *p,int flags,...) {
    const char *dest=allowed(p);
    if(!dest)return -1;
    if((flags&O_ACCMODE)!=O_RDONLY || (flags&O_CREAT))_exit(98);
    return __real_open(dest,flags);
}
FILE *__wrap___fopen_rb_ca(const char *p,FILE *f,void *b,size_t n) {
    const char *dest=allowed(p);
    if(!dest)return NULL;
    return __real___fopen_rb_ca(dest,f,b,n);
}
#else
/* Harden only this process after loader startup; even regressed paths in
 * either PIE may not open any file or start socket activity. */
static int lockdown(void) {
    typedef struct {uint16_t op;uint8_t jt,jf;uint32_t k;} insn;
    struct {unsigned short n;const insn *code;} prog;
    static const insn code[]={
        {0x20,0,0,0}, {0x15,6,0,2}, {0x15,5,0,257}, {0x15,4,0,437},
        {0x15,3,0,41}, {0x15,2,0,42}, {0x15,1,0,53}, {0x06,0,0,0x7fff0000},
        {0x06,0,0,0x0005000d}
    };
    prog.n=sizeof code/sizeof *code;prog.code=code;
    long r;
    register long a4 __asm__("r10")=0,a5 __asm__("r8")=0,a6 __asm__("r9")=0;
    __asm__ volatile("syscall":"=a"(r):"a"(157L),"D"(38L),"S"(1L),"d"(0L),
                     "r"(a4),"r"(a5),"r"(a6):"rcx","r11","memory");
    if(r)return -1;
    __asm__ volatile("syscall":"=a"(r):"a"(317L),"D"(1L),"S"(0L),"d"(&prog):"rcx","r11","memory");
    return r!=0;
}
#endif
static uint64_t digest=0xcbf29ce484222325ULL;
static unsigned total;
static void h(unsigned b){digest=(digest^b)*0x100000001b3ULL;}
static void text(const char *p) {for(;*p;p++)h((unsigned char)*p);h(0);}
static const char absent[]="not-published";
#define REQ(x) do {if(!(x)){fprintf(stderr,"service line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int trial(const char *name,int p,const char *proto,unsigned off,size_t width)
{
    union { char b[96]; unsigned long u[12]; } area;
    memset(area.b,0xa5,sizeof area.b);
    char *buf=area.b+8+off;
    struct servent ent={(char*)absent,NULL,197,(char*)absent}, *out=&ent;
    errno=67;
    int r=name?getservbyname_r(name,proto,&ent,buf,width,&out):
               getservbyport_r(p,proto,&ent,buf,width,&out);
    int observed_errno=errno;
    REQ((r==0)==(out!=NULL));
    REQ(!out || out==&ent);
    h((unsigned)r);h((unsigned)observed_errno);h((unsigned)ent.s_port);
    text(ent.s_proto);
    if(ent.s_aliases) {
        const uintptr_t start=(uintptr_t)buf;
        const uintptr_t aliases=(uintptr_t)ent.s_aliases;
        size_t pad=(size_t)(-start&7);
        REQ(aliases==start+pad && width>=pad+16);
        REQ(ent.s_aliases[0]==ent.s_name && !ent.s_aliases[1]);
        h(1);
        if(name){REQ(ent.s_name==name);text(ent.s_name);}
        else{
            REQ((uintptr_t)ent.s_name==aliases+16);
            const char *end=memchr(ent.s_name,0,width-pad-16);
            h(end!=NULL);
            if(end)text(ent.s_name);
            else for(size_t i=0;i<width-pad-16;i++)h((unsigned char)ent.s_name[i]);
        }
        for(size_t i=0;i<pad;i++)REQ((unsigned char)buf[i]==0xa5);
    }else {
        REQ(ent.s_name==absent && ent.s_proto==absent && ent.s_port==197);
        for(size_t i=0;i<width;i++)REQ((unsigned char)buf[i]==0xa5);
        h(0);
    }
    for(size_t i=0;i<8+off;i++)REQ((unsigned char)area.b[i]==0xa5);
    for(size_t i=8+off+width;i<sizeof area.b;i++)REQ((unsigned char)area.b[i]==0xa5);
    ++total;return 0;
}
int main(int argc,char **argv) {
#ifndef PATH_FREE
    REQ(argc==2);
    fixture=argv[1];
#else
    (void)argc;(void)argv;
    REQ(!lockdown());
#endif
    const char *protocols[]={NULL,"tcp","udp","icmp","TCP",""};
    for(unsigned i=0;i<sizeof protocols/sizeof *protocols;i++) {
        const char *p=protocols[i];
        for(unsigned a=0;a<8;a++)for(size_t n=0;n<=38;n++){
            REQ(!trial("123",0,p,a,n)); REQ(!trial("@",0,"icmp",a,n));
            REQ(!trial(NULL,htons(431),"icmp",a,n));
#ifndef PATH_FREE
            REQ(!trial("chosen",0,p,a,n)); REQ(!trial("alias-t",0,p,a,n));
            REQ(!trial(NULL,htons(431),p,a,n));
            REQ(!trial(NULL,htons(432),p,a,n));
            REQ(!trial(NULL,htons(54321),p,a,n));
#endif
        }
    }
#ifndef PATH_FREE
    {
        const char *keys[]={"chosen","weak-prefix","forty","other-alias","absent","000","431x","-9",
            "", "comment-only","vl-alias","partial-prefix","alpha+bravo"};
        for(unsigned i=0;i<sizeof keys/sizeof *keys;i++) REQ(!trial(keys[i],0,NULL,3,49));
        const unsigned ports[]={431,432,433,434,436,437,438,440,0,65535};
        for(unsigned i=0;i<sizeof ports/sizeof *ports;i++){
            REQ(!trial(NULL,htons(ports[i]),NULL,1,49));
            REQ(!trial(NULL,htons(ports[i])|0x12340000,"udp",0,49));
        }
    }
    struct servent *a=getservbyname("chosen",NULL),*b=getservbyport(htons(431),"tcp");
    REQ(a && b && a!=b && a->s_port==htons(432) && b->s_port==htons(431) &&
        !strcmp(a->s_name,"chosen") && !strcmp(b->s_name,"chosen") &&
        !strcmp(a->s_proto,"udp") && !strcmp(b->s_proto,"tcp"));
    REQ(!getservbyport(htons(433),NULL)); /* static name area only 16 bytes */
    REQ(!getservbyname("99999999999999999999999999",NULL) && errno==ERANGE);
    const int errors[]={EACCES,ENOENT,ENOTDIR,EIO,EMFILE};
    for(unsigned j=0;j<sizeof errors/sizeof *errors;j++){
        injected=errors[j];
        REQ(!trial("chosen",0,"tcp",0,31));
        REQ(!trial(NULL,htons(431),NULL,0,31));
    }
    REQ(calls>100);
#else
    errno=0;
    REQ(open("/fixture-must-deny-open",O_RDONLY)==-1 && errno==EACCES);
#endif
    printf("service %u %" PRIx64 "\n",total,digest);
    return 99;
}
