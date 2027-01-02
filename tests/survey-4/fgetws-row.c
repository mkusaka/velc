#define _GNU_SOURCE
#include <assert.h>
#include <inttypes.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <wchar.h>

static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
int main(int argc,char **argv)
{
    static const size_t widths[]={2,16,64,256,1024};
    static const unsigned char code[4][4]={{'a'},{0xc3,0xa9},{0xe2,0x82,0xac},{0xf0,0x9f,0x98,0x80}};
    const unsigned wcs[]={L'a',0xe9,0x20ac,0x1f600};
    const int timed=argc==2&&!strcmp(argv[1],"time");
    static unsigned char data[4096]; static wchar_t out[1025];
    for(unsigned mode=0;mode<3;mode++) {
        assert(setlocale(LC_ALL,mode==0?"C":"C.UTF-8"));
        for(unsigned v=0;v<sizeof widths/sizeof *widths;v++) {
            size_t n=widths[v],p=0;
            for(size_t i=0;i<n-1;i++) {
                unsigned k=mode==2?i%4:0;
                memcpy(data+p,code[k],k+1);p+=k+1;
            }
            data[p++]='\n';
            FILE *fp=fmemopen(data,p,"r");assert(fp);
            assert(fgetws(out,(int)n+1,fp)==out&&out[n-1]==L'\n'&&!out[n]);
            for(size_t i=0;i<n-1;i++)assert(out[i]==(wchar_t)wcs[mode==2?i%4:0]);
            printf("fgetws/memory/rewind/%u/%zu",mode,n);
            if(timed) {
                unsigned reps=262144/(unsigned)n;
                if(reps>8192)reps=8192;
                uint64_t start=ticks();
                for(unsigned j=0;j<reps;j++) {rewind(fp);assert(fgetws(out,(int)n+1,fp)==out);}
                printf(" %" PRIu64 " %u",ticks()-start,reps);
            }
            putchar('\n');
            assert(!fclose(fp));
        }
    }
}
