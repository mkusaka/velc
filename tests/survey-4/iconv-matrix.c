#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <iconv.h>
#include <inttypes.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
static void pair(const char *tag, const char *to,const char *from, char *src,size_t used,const char *want,size_t amount,int timed)
{
    char buf[16384];
    iconv_t cd=iconv_open(to,from); assert(cd!=(iconv_t)-1);
    char *s=src,*d=buf; size_t left=used,space=sizeof buf;
    assert(iconv(cd,&s,&left,&d,&space)==0&&!left&&d-buf==(ptrdiff_t)amount&&!memcmp(buf,want,amount));
    printf("%s",tag);
    if(timed) {
        const unsigned reps=262144/(unsigned)used+1;
        uint64_t start=ticks();
        for(unsigned j=0;j<reps;j++) {
            s=src;d=buf;left=used;space=sizeof buf;
            assert(iconv(cd,&s,&left,&d,&space)==0);
        }
        printf(" %" PRIu64 " %u",ticks()-start,reps);
    }
    putchar('\n');
    assert(!iconv_close(cd));
}
int main(int argc,char **argv)
{
    static const unsigned widths[]={1,2,3,4};
    static const unsigned char utf[4][4]={{'w'},{0xc3,0xa9},{0xe2,0x82,0xac},{0xf0,0x9f,0x98,0x80}};
    static const unsigned short u16[4][2]={{'w'},{0xe9},{0x20ac},{0xd83d,0xde00}};
    static const size_t lengths[]={1,16,128,1024};
    char u[4096], w[4096], tag[96];
    int timed=argc==2&&!strcmp(argv[1],"time");
    for(unsigned dir=0;dir<5;dir++) {
        int be=dir==1||dir==3||dir==4;
        const char *wide=dir==4?"UTF-16":be?"UTF-16BE":"UTF-16LE";
        for(unsigned form=0;form<5;form++)for(unsigned at=0;at<4;at++) {
            size_t a=0,b=0,len=lengths[at];
            for(size_t i=0;i<len;i++) {
                unsigned k=form==4?i%4:form;
                memcpy(u+a,utf[k],widths[k]); a+=widths[k];
                for(unsigned j=0;j<(k==3?2u:1u);j++) {
                    w[b++]=(char)(u16[k][j]>>(be?8:0));
                    w[b++]=(char)(u16[k][j]>>(be?0:8));
                }
            }
            const char *from=dir<2||dir==4?"UTF-8":wide,*to=dir<2||dir==4?wide:"UTF-8";
            snprintf(tag,sizeof tag,"iconv/%s-to-%s/form%u/%zu",from,to,form,len);
            if(dir<2||dir==4)pair(tag,to,from,u,a,w,b,timed);
            else pair(tag,to,from,w,b,u,a,timed);
        }
    }
    static char latin[]={0x77,(char)0xe9};
    static char latin_out[]={0x77,(char)0xc3,(char)0xa9};
    static char jp[]={(char)0x82,(char)0xa0};
    static char jp_out[]={(char)0xe3,(char)0x81,(char)0x82};
    pair("iconv/latin1-control","UTF-8","ISO-8859-1",latin,sizeof latin,latin_out,sizeof latin_out,timed);
    pair("iconv/shift-jis-control","UTF-8","SHIFT_JIS",jp,sizeof jp,jp_out,sizeof jp_out,timed);
}
