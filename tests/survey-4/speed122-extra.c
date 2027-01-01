#define _GNU_SOURCE 1
#include <arpa/inet.h>
#include <assert.h>
#include <inttypes.h>
#include <langinfo.h>
#include <locale.h>
#include <math.h>
#include <netdb.h>
#include <pthread.h>
#include <regex.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wchar.h>
#include <wctype.h>

static int timed;
static volatile double scratch;
static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
#define RUN(tag,n,action,ok) do { \
    action; assert(ok); \
    if(timed) { uint64_t start=ticks(); for(unsigned k_=0;k_<(n);k_++){action;} \
        printf("%s %" PRIu64 " %u\n",tag,ticks()-start,(unsigned)(n)); } \
    else puts(tag); \
} while(0)

static int vprint(char *out,size_t n,const char *fmt,...)
{
    va_list args; va_start(args,fmt);
    int r=vsnprintf(out,n,fmt,args); va_end(args); return r;
}
static int vscan(const char *in,const char *fmt,...)
{
    va_list args; va_start(args,fmt);
    int r=vsscanf(in,fmt,args); va_end(args); return r;
}
static void formatting(void)
{
    char out[512], s[64]; int r,n; unsigned u; double f; long double ld;
    volatile double x=0.123456789123, y=123456789123.0;
    volatile long double lx=1.234567891234567891L;
    RUN("snprintf/literal",8192,r=snprintf(out,sizeof out,"literal string"),r==14&&!strcmp(out,"literal string"));
    RUN("snprintf/signed",8192,r=snprintf(out,sizeof out,"%d",-188416),r==7&&!strcmp(out,"-188416"));
    RUN("snprintf/padded-unsigned",8192,r=snprintf(out,sizeof out,"%+08d:%-12u",179,80000u),r==21);
    RUN("snprintf/hex-prefix",8192,r=snprintf(out,sizeof out,"%#018llx",0x123456789abcdefULL),r==18);
    RUN("snprintf/octal",8192,r=snprintf(out,sizeof out,"%#o",0777777u),r==7);
    RUN("snprintf/string-precision",8192,r=snprintf(out,sizeof out,"%20.7s","interpolation"),r==20);
    RUN("snprintf/fixed-short",8192,r=snprintf(out,sizeof out,"%.6f",x),r==8);
    RUN("snprintf/fixed-long",8192,r=snprintf(out,sizeof out,"%.30f",y),r==43);
    RUN("snprintf/scientific",8192,r=snprintf(out,sizeof out,"%.15e",x),r==21);
    RUN("snprintf/general",8192,r=snprintf(out,sizeof out,"%.15g",y),r>0);
    RUN("snprintf/hexfloat",8192,r=snprintf(out,sizeof out,"%a",x),r>0);
    RUN("snprintf/long-double-exp",8192,r=snprintf(out,sizeof out,"%.25Le",lx),r==31);
    RUN("vsnprintf/mixed",8192,r=vprint(out,sizeof out,"%d/%s/%0.5e",9,"both",x),r>0);
    RUN("sprintf/unsigned",8192,r=sprintf(out,"%u",126612224u),r==9);
    RUN("swprintf/ascii",4096,r=swprintf((wchar_t[64]){0},64,L"%ls/%d",L"locale",27),r==9);
    RUN("sscanf/signed",8192,r=sscanf(" -188416!","%d",&n),r==1&&n==-188416);
    RUN("sscanf/hex",8192,r=sscanf("0x6a77bcbf!","%x",&u),r==1&&u==0x6a77bcbfu);
    RUN("sscanf/octal",8192,r=sscanf("01234567!","%o",&u),r==1&&u==01234567u);
    RUN("sscanf/scanset",8192,r=sscanf("abcde111!","%16[a-z]",s),r==1&&!strcmp(s,"abcde"));
    RUN("sscanf/leading-space",8192,r=sscanf("                         token","%12s",s),r==1&&!strcmp(s,"token"));
    RUN("sscanf/decimal",8192,r=sscanf("-0.123456789123!","%lf",&f),r==1&&f<0);
    RUN("sscanf/exponent",8192,r=sscanf("1.234567891234e+150!","%lf",&f),r==1&&f>1e150);
    RUN("sscanf/hexfloat",8192,r=sscanf("0x1.3fab69p-75!","%la",&f),r==1&&f>0);
    RUN("sscanf/long-double-exp",8192,r=sscanf("1.2345678912348911234e-1400!","%Le",&ld),r==1&&ld>0);
    RUN("vsscanf/mixed",8192,r=vscan("31:77:OK","%d:%x:%8s",&n,&u,s),r==3&&n==31&&u==119&&!strcmp(s,"OK"));
    memset(out,0,sizeof out);
    FILE *fp=fmemopen(out,sizeof out,"w+"); assert(fp);
    RUN("fprintf/memory-mixed",4096,rewind(fp); r=fprintf(fp,"%d/%s/%0.5e",9,"both",x),r>0);
    assert(!fclose(fp));
    static const char parsed[]="9 both 1.23456e-01\n";
    fp=fmemopen((void *)parsed,strlen(parsed),"r"); assert(fp);
    RUN("fscanf/memory-mixed",4096,rewind(fp); r=fscanf(fp,"%d %15s %lf",&n,s,&f),r==3&&n==9&&!strcmp(s,"both")&&f>0);
    assert(!fclose(fp));
}

static void streams(void)
{
    static char text[16385], out[16385], storage[16385];
    const size_t sizes[]={1,8,64,512,4096,16384}; char tag[64];
    size_t r; char *p; memset(text,'a',sizeof text);
    for (size_t k=0;k<sizeof sizes/sizeof *sizes;k++) {
        size_t len=sizes[k]; unsigned reps=(unsigned)(262144/len); if(reps>8192)reps=8192;
        text[len-1]='\n';
        FILE *src=fmemopen(text,len,"r"), *dst=fmemopen(storage,sizeof storage,"w+"); assert(src&&dst);
        snprintf(tag,sizeof tag,"fread/memory/%zu",len);
        RUN(tag,reps,rewind(src); r=fread(out,1,len,src),r==len&&!memcmp(text,out,len));
        snprintf(tag,sizeof tag,"fgets/memory/%zu",len);
        RUN(tag,reps,rewind(src); p=fgets(out,(int)len+1,src),p==out&&strlen(out)==len);
        snprintf(tag,sizeof tag,"fwrite/memory/%zu",len);
        RUN(tag,reps,rewind(dst); r=fwrite(text,1,len,dst),r==len);
        assert(!fclose(src)&&!fclose(dst)); text[len-1]='a';
        FILE *file=fopen("input","r"), *sink=fopen("/dev/null","w"); assert(file&&sink);
        if(len==1) {
            snprintf(tag,sizeof tag,"fgetc/file-hot");
            RUN(tag,8192,r=(size_t)fgetc(file),r<128);
            snprintf(tag,sizeof tag,"fputc/dev-null-hot");
            RUN(tag,8192,r=(size_t)fputc('a',sink),r=='a');
        }
        assert(!fclose(file)&&!fclose(sink));
        file=fopen("input","r"); assert(file);
        snprintf(tag,sizeof tag,"fread/file-hot/%zu",len);
        RUN(tag,reps,r=fread(out,1,len,file),r==len);
        assert(!fclose(file));
        sink=fopen("/dev/null","w"); assert(sink); assert(!setvbuf(sink,NULL,_IONBF,0));
        snprintf(tag,sizeof tag,"fwrite/dev-null-unbuffered/%zu",len);
        RUN(tag,reps,r=fwrite(text,1,len,sink),r==len);
        assert(!fclose(sink));
    }
}

static void *churn(void *arg)
{
    size_t stride=(uintptr_t)arg;
    for(unsigned i=0;i<256;i++) {
        char *p=malloc(24+(i%32)*stride); assert(p); *p=(char)i; free(p);
    }
    return NULL;
}
static void alloc_round(int mixed,int cross)
{
    void *p[64];
    for(size_t i=0;i<64;i++) {
        size_t n=mixed ? 8+(i*273)%4096 : 64;
        p[i]=malloc(n); assert(p[i]); ((volatile char *)p[i])[n-1]=7;
    }
    for(size_t i=0;i<64;i++)free(p[cross ? (i*37)%64 : 63-i]);
}
static void *remote_free(void *slots)
{
    void **p=slots;
    for(unsigned i=0;i<256;i++) free(p[i]);
    return NULL;
}
static void transfer(void)
{
    pthread_t thread;
    void *p[256];
    for(unsigned i=0;i<256;i++) {p[i]=malloc(32+i%37); assert(p[i]);}
    assert(!pthread_create(&thread,NULL,remote_free,p));
    assert(!pthread_join(thread,NULL));
}
static void allocation(void)
{
    char tag[64]; void *p; volatile size_t sizes[]={8,64,1024,16384,131072};
    for (unsigned i=0;i<5;i++) {
        snprintf(tag,sizeof tag,"malloc-free/same/%zu",sizes[i]);
        RUN(tag,8192,p=malloc(sizes[i]); assert(p); *(volatile char*)p=3; free(p),1);
    }
    RUN("malloc-free/batch64-LIFO",256,alloc_round(0,0),1);
    RUN("malloc-free/mixed64-permute",256,alloc_round(1,1),1);
    RUN("calloc/touch-first/4096",8192,p=calloc(1,4096); assert(p); assert(*(volatile char*)p==0); free(p),1);
    RUN("realloc/grow64-to-4096",4096,p=malloc(64); assert(p); p=realloc(p,4096); assert(p); free(p),1);
    RUN("posix_memalign/64-512",8192,assert(!posix_memalign(&p,64,512)); assert((uintptr_t)p%64==0); free(p),1);
    pthread_t t;
    RUN("malloc-free/threads-create-join",64,assert(!pthread_create(&t,NULL,churn,(void *)16)); churn((void*)32); assert(!pthread_join(t,NULL)),1);
    RUN("malloc-free/remote-free256",64,transfer(),1);
}

static int cmp(const void *a,const void *b)
{
    int x=*(const int*)a,y=*(const int*)b; return (x>y)-(x<y);
}
static void sorting_regex(void)
{
    static int data[4096], seed[4096]; char tag[64];
    for(unsigned shape=0;shape<5;shape++) {
        for(unsigned i=0;i<4096;i++) seed[i]=shape==0?(i*1657)%4096:shape==1?i:shape==2?4095-i:shape==3?5:(i*37)%17;
        snprintf(tag,sizeof tag,"qsort/4096/%s",(const char*const[]){"permutation","sorted","reverse","equal","few-keys"}[shape]);
        RUN(tag,16,memcpy(data,seed,sizeof data); qsort(data,4096,sizeof *data,cmp),data[0]<=data[4095]);
        for(unsigned i=1;i<4096;i++) assert(data[i-1]<=data[i]);
    }
    regex_t re; regmatch_t match[4]; int rc;
    const char *patterns[]={"^literal[0-9]+$","^([[:alpha:]]+)-([0-9]+)-(red|blue)$","a.*(blue|green)$","^(a|aa)+z$"};
    const char *inputs[]={"literal1729","word-1729-blue","a123b456c789blue","aaaaaaaaaaaaaaaaaaaaaaaaab"};
    for(unsigned i=0;i<4;i++) {
        snprintf(tag,sizeof tag,"regcomp-free/%u",i);
        RUN(tag,512,rc=regcomp(&re,patterns[i],REG_EXTENDED); assert(!rc); regfree(&re),rc==0);
        assert(!regcomp(&re,patterns[i],REG_EXTENDED));
        snprintf(tag,sizeof tag,"regexec/%u",i);
        RUN(tag,1024,rc=regexec(&re,inputs[i],4,match,0),rc==(i==3?REG_NOMATCH:0));
        regfree(&re);
    }
}

static void time_locale_address(void)
{
    struct tm tm, origin; char buf[256]; int r; time_t t=1688212345, value;
    assert(!setenv("TZ","EST5EDT,M3.2.0/2,M11.1.0/2",1)); tzset();
    assert(localtime_r(&t,&origin));
    RUN("localtime_r/posix-rule",8192,r=localtime_r(&t,&tm)!=NULL,r);
    RUN("gmtime_r/epoch",8192,r=gmtime_r(&t,&tm)!=NULL,r);
    RUN("mktime/posix-active",8192,tm=origin; value=mktime(&tm),value==t);
    RUN("mktime/posix-dst-unknown",8192,tm=origin; tm.tm_isdst=-1; value=mktime(&tm),value==t);
    RUN("timegm/normalize",8192,tm=origin; tm.tm_sec+=60; value=timegm(&tm),value>0);
    RUN("strftime/ISO-relative",8192,r=(int)strftime(buf,sizeof buf,"%Y-%m-%d %T %z %Z %V",&origin),r>0);
    RUN("strftime/locale-names",8192,r=(int)strftime(buf,sizeof buf,"%A %-d %B %p %c",&origin),r>0);
    RUN("strptime/ISO",8192,memset(&tm,0,sizeof tm); r=strptime("2023-09-17 19:10:22","%Y-%m-%d %T",&tm)!=NULL,r&&tm.tm_year==123);
    assert(setlocale(LC_CTYPE,"C.UTF-8"));
    RUN("locale/nl_langinfo-codeset",8192,r=nl_langinfo(CODESET)[0]!=0,r);
    RUN("locale/localeconv",8192,r=localeconv()->decimal_point[0]=='.',r);
    RUN("locale/newlocale-free",4096,locale_t loc=newlocale(LC_ALL_MASK,"C.UTF-8",0); r=loc!=0; if(loc)freelocale(loc),r);
    RUN("strcoll/UTF8-miss",8192,r=strcoll("éclair","éclairs"),r<0);
    RUN("strxfrm/UTF8-copy",8192,r=(int)strxfrm(buf,"éclairs",sizeof buf),r==8);
    RUN("towlower/UTF8",8192,r=(int)towlower(L'Ä'),r==L'ä');
    static const char *const numeric[]={"127.0.0.1","2001:db8:3:4::a","::ffff:192.0.2.1","fe80::1%1","256.1.2.3"};
    struct addrinfo hints={.ai_flags=AI_NUMERICHOST|AI_NUMERICSERV,.ai_socktype=SOCK_STREAM};
    struct addrinfo *ai; char tag[64];
    for(unsigned i=0;i<5;i++) {
        snprintf(tag,sizeof tag,"getaddrinfo/numeric/%u",i);
        RUN(tag,2048,ai=NULL; r=getaddrinfo(numeric[i],"443",&hints,&ai); if(!r)freeaddrinfo(ai),i==4?r==EAI_NONAME:r==0);
    }
    unsigned char ip[16];
    RUN("inet_pton/ipv6-full",8192,r=inet_pton(AF_INET6,"2001:0db8:1a2b:3c4d:5e6f:00fe:ff00:aaaa",ip),r==1);
    RUN("inet_ntop/ipv6-compress",8192,r=inet_ntop(AF_INET6,ip,buf,sizeof buf)!=NULL,r);
}

#define MATH1(fn,arg) do { volatile double a_=(arg); RUN("math/" #fn,8192,scratch=fn(a_),isfinite(scratch)); } while(0)
#define MATH2(fn,arg,b) do { volatile double a_=(arg), b_=(b); RUN("math/" #fn,8192,scratch=fn(a_,b_),isfinite(scratch)); } while(0)
static void math_rows(void)
{
    MATH1(sin,1277.12); MATH1(cos,14749.1); MATH1(tan,8711.1);
    MATH1(sinf,1729.42); MATH1(cosf,1729.0); MATH1(tanf,1429.1);
    MATH1(sinl,314159.1); MATH1(cosl,271828.1); MATH1(tanl,30001.0);
    MATH1(asin,0.91); MATH1(acos,0.71); MATH1(atan,3.122); MATH2(atan2,0.171,3.555);
    MATH1(sinh,4.33); MATH1(cosh,4.33); MATH1(tanh,2.11); MATH1(asinh,3.41); MATH1(acosh,3.41); MATH1(atanh,0.81);
    MATH1(exp,4.21); MATH1(exp2,7.77); MATH1(expm1,0.389); MATH1(expl,41.5);
    MATH1(log,9818.0); MATH1(log2,9818.0); MATH1(log10,9818.0); MATH1(log1p,0.299); MATH1(logl,9818.0);
    MATH2(pow,1.414,66.13); MATH2(powl,1.414,66.13); MATH1(sqrt,99.231); MATH1(cbrt,99.231);
    MATH2(hypot,3997.8,19.7); MATH2(hypotl,3997.8,19.7); MATH2(fmod,1.7e99,0.217); MATH2(remainder,1.7e99,0.217);
    MATH1(erf,0.823); MATH1(erfc,2.13); MATH1(erfcf,2.13); MATH1(erfcl,2.13);
    MATH1(tgamma,9.13); MATH1(lgamma,9.13); MATH1(tgammal,9.13); MATH1(lgammal,-9.13);
    MATH1(j0,18.13); MATH1(j1,18.13); MATH1(y0,18.13); MATH1(y1,18.13); MATH2(jn,12,27.0); MATH2(yn,12,27.0);
}

int main(int argc,char **argv)
{
    timed=argc==2&&!strcmp(argv[1],"time");
    formatting(); streams(); allocation(); sorting_regex(); time_locale_address(); math_rows();
    return 0;
}
