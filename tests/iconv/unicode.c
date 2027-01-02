#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <iconv.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static size_t scalar_utf8(uint32_t c,unsigned char *b)
{
    if(c<0x80) {b[0]=c;return 1;}
    if(c<0x800) {b[0]=0xc0|(c>>6);b[1]=0x80|(c&63);return 2;}
    if(c<0x10000) {b[0]=0xe0|(c>>12);b[1]=0x80|((c>>6)&63);b[2]=0x80|(c&63);return 3;}
    b[0]=0xf0|(c>>18);b[1]=0x80|((c>>12)&63);b[2]=0x80|((c>>6)&63);b[3]=0x80|(c&63);return 4;
}
static size_t scalar_utf16(uint32_t c,unsigned char *b,int be)
{
    uint32_t lo=c;
    if(c>=0x10000) {c-=0x10000;lo=0xd800+(c>>10);}
    b[be]=lo&255;b[!be]=lo>>8;
    if(lo<0xd800||lo>=0xe000)return 2;
    lo=0xdc00+(c&1023);
    b[2+be]=lo&255;b[2+!be]=lo>>8;
    return 4;
}
static void exact(iconv_t cd,unsigned char *from,size_t n,const unsigned char *to,size_t m)
{
    unsigned char out[6]={0x5a,0x5a,0x5a,0x5a,0x5a,0x5a};
    char *p=(char *)from,*q=(char *)out+1;
    size_t left=n,room=m;
    errno=91;
    assert(!iconv(cd,&p,&left,&q,&room)&&errno==91);
    assert(!left&&!room&&p==(char *)from+n&&q==(char *)out+1+m);
    assert(out[0]==0x5a&&out[m+1]==0x5a&&!memcmp(out+1,to,m));
}
static void guard(iconv_t cd,unsigned char *src,unsigned char *dst,const unsigned char *data,size_t n,size_t cap)
{
    memcpy(src-n,data,n); memset(dst-cap,0x5a,cap);
    char *p=(char *)src-n,*q=(char *)dst-cap;
    size_t left=n,room=cap;
    errno=91;
    size_t rc=iconv(cd,&p,&left,&q,&room);
    int e=errno;
    assert(left<=n&&room<=cap&&p==(char *)src-left&&q==(char *)dst-room);
    printf("%d %d %zu %zu",rc==(size_t)-1,e,n-left,cap-room);
    for(size_t i=0;i<cap;i++)printf(" %02x",(dst-cap)[i]);
    putchar('\n');
}
static void asian_rows(unsigned char *src,unsigned char *dst)
{
    const char *names[]={"EUC-JP","EUC-KR","SHIFT_JIS","ISO-2022-JP"};
    iconv_t reverse[3];
    for(size_t i=0;i<3;i++){
        reverse[i]=iconv_open(names[i==0?0:i+1],"UTF-32LE");
        assert(reverse[i]!=(iconv_t)-1);
    }
    for(size_t k=0;k<2;k++){
        iconv_t dec=iconv_open("UTF-32LE",names[k]);
        assert(dec!=(iconv_t)-1);
        for(unsigned row=0;row<(k?93u:84u);row++)for(unsigned col=0;col<94;col++){
            unsigned char bytes[]={0xa1+row,0xa1+col};
            guard(dec,src,dst,bytes,2,4);
            if(k==0){
                unsigned char scalar[4];
                char *in=(char *)bytes,*out=(char *)scalar;
                size_t left=2,room=sizeof scalar;
                size_t rc=iconv(dec,&in,&left,&out,&room);
                if(rc==(size_t)-1)continue;
                assert(!rc&&!left&&!room);
                for(size_t i=0;i<3;i++)guard(reverse[i],src,dst,scalar,sizeof scalar,8);
            }
        }
        if(k==1){
            static const unsigned char extension[][2]={{0x81,0x41},{0xa1,0x41},{0xc6,0x52}};
            for(size_t i=0;i<sizeof extension/sizeof *extension;i++)guard(dec,src,dst,extension[i],2,4);
        }
        assert(!iconv_close(dec));
    }
    for(size_t i=0;i<3;i++)assert(!iconv_close(reverse[i]));
}
int main(void)
{
    size_t page=(size_t)sysconf(_SC_PAGESIZE);
    unsigned char *mem=mmap(NULL,4*page,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    assert(mem!=MAP_FAILED&&!mprotect(mem+page,page,PROT_NONE)&&!mprotect(mem+3*page,page,PROT_NONE));
    static const unsigned char bad8[][8]={
        {'a',0x80}, {'a',0xc0,0x80}, {'a',0xe0,0x9f,0x80}, {'a',0xed,0xa0,0x80},
        {'a',0xf4,0x90,0x80,0x80}, {'a',0xe2,0x82,0xac}, {'a',0xf0,0x9f,0x98,0x80},
        {'a',0xe2,'x'}, {'a',0xff}, {'a',0xc2,0x80},
    };
    static const uint16_t bad16[][3]={{'a',0xdc00,0}, {'a',0xd800,0x0041}, {'a',0xd83d,0xde00}, {'a',0x20ac,0}};
    for(int be=0;be<=1;be++) {
        const char *wide=be?"UTF-16BE":"UTF-16LE";
        iconv_t enc=iconv_open(wide,"UTF-8"),dec=iconv_open("UTF-8",wide);
        assert(enc!=(iconv_t)-1&&dec!=(iconv_t)-1);
        for(uint32_t c=0;c<0x110000;c++) {
            if(c>=0xd800&&c<0xe000)continue;
            unsigned char a[5],b[5]; size_t n=scalar_utf8(c,a+1),m=scalar_utf16(c,b+1,be);
            exact(enc,a+1,n,b+1,m);
            exact(dec,b+1,m,a+1,n);
        }
        for(size_t i=0;i<sizeof bad8/sizeof *bad8;i++)
            for(size_t n=1;n<=5;n++)for(size_t cap=0;cap<=8;cap++)
                guard(enc,mem+page,mem+3*page,bad8[i],n,cap);
        static const unsigned char ascii_then_bad[]={'a','b','c','d','e','f','g','h',0xf0,0x9f,'x',0};
        for(size_t n=8;n<=sizeof ascii_then_bad;n++)for(size_t cap=0;cap<=16;cap++)
            guard(enc,mem+page,mem+3*page,ascii_then_bad,n,cap);
        for(size_t i=0;i<sizeof bad16/sizeof *bad16;i++) {
            unsigned char bytes[6];
            for(size_t j=0;j<3;j++) {
                bytes[2*j+be]=bad16[i][j];bytes[2*j+!be]=bad16[i][j]>>8;
            }
            for(size_t n=1;n<=6;n++)for(size_t cap=0;cap<=8;cap++)
                guard(dec,mem+page,mem+3*page,bytes,n,cap);
        }
        unsigned char both[20]={'a',0,0,0};
        both[8]=0xf0;both[9]=0x9f;both[10]=0x98;both[11]=0x80;
        char *p=(char *)both+8,*q=(char *)both+6;
        size_t left=4,room=4;
        assert(!iconv(enc,&p,&left,&q,&room)&&!left&&!room);
        unsigned char expected[4];scalar_utf16(0x1f600,expected,be);
        assert(!memcmp(both+6,expected,4));
        for(unsigned i=0;i<3;i++)scalar_utf16('a'+i,both+2*i,be);
        p=q=(char *)both;left=6;room=3;
        assert(!iconv(dec,&p,&left,&q,&room)&&!left&&!room&&!memcmp(both,"abc",3));
        assert(!iconv_close(enc)&&!iconv_close(dec));
    }
    asian_rows(mem+page,mem+3*page);
    assert(!munmap(mem,4*page));
}
