#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

static void check(int ok,int line) {
    if(!ok){fprintf(stderr,"fixture line %d (errno %d)\n",line,errno);exit(1);}
}
#define CK(b) check((b),__LINE__)

static void one(int locale,int id,int n,int byte,
        const unsigned char *input,size_t len) {
    unsigned char data[32];
    CK(len <= sizeof data);
    memcpy(data,input,len);
    FILE *f=fmemopen(data,len,"r");
    CK(f && (!byte || fwide(f,-1)==-1));
    size_t page=(size_t)sysconf(_SC_PAGESIZE), slots=n>0?(size_t)n:1;
    CK(page>=1024);
    unsigned char *area=mmap(NULL,page*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    CK(area!=MAP_FAILED && mprotect(area+page,page,PROT_READ|PROT_WRITE)==0);
    wchar_t *d=(wchar_t *)(area+2*page)-slots;
    for(int call=0;call<3;call++) {
        const wchar_t sentinel=(wchar_t)0x33333333;
        d[-1]=sentinel;
        for(size_t i=0;i<slots;i++)d[i]=sentinel;
        errno=61;
        wchar_t *got=fgetws(d,n,f);
        int err=errno,eof=!!feof(f),bad=!!ferror(f),orient=fwide(f,0);
        off_t pos=ftello(f);
        CK((got==NULL || got==d) && got!=(wchar_t *)-1 && d[-1]==sentinel);
        if(n<=0)CK(d[0]==sentinel && got==(n==0?d:NULL) && !eof && !bad && pos==0);
        if(n<0)CK(err==EINVAL);
        if(n==0)CK(err==61);
        if(n==1)CK(!got && d[0]==0 && !eof && !bad && pos==0);
        if(n>1 && got) {
            size_t j=0;
            while(j<slots && d[j]!=0 && d[j]!=sentinel)j++;
            CK(j<slots && d[j]==0);
        }
        printf("%d %d %d %d %d %d %d %d %d %lld",locale,id,n,byte,call,
            got!=NULL,err,eof,bad,(long long)pos);
        printf(" %d",orient);
        for(size_t j=0;j<slots;j++)printf(" %08x",(unsigned)d[j]);
        putchar('\n');
        if(bad)clearerr(f);
    }
    CK(fclose(f)==0 && munmap(area,page*3)==0);
}

/* A negative size is undefined, and musl writes in front of the buffer. With an
 * argument only the native rejection of such sizes is checked. */
int main(int argc,char **argv) {
    (void)argv;
    const int low=argc>1?-2:0, high=argc>1?0:10;
    const unsigned char a[]={0,'X','\n','A'};
    const unsigned char b[]={'A','B','C','D','\n','E'};
    const unsigned char c[]={'\n','D','E'};
    const unsigned char d[]={0xc3,0xa9,0xe2,0x82,0xac,0xf0,0x9f,0x98,0x80,'\n','Z'};
    const unsigned char e[]={'P',0xe2,'T','\n'};
    const unsigned char f[]={'P',0xf0,0x9f,0x98};
    const unsigned char g[]={'\n'};
    const unsigned char h[]={'A','B','C','D','E','F','G','H',0xc3,0xa9,'Q','\n','!'};
    const unsigned char *inputs[]={a,b,c,d,e,f,g,h};
    const size_t lengths[]={sizeof a,sizeof b,sizeof c,sizeof d,sizeof e,sizeof f,0,sizeof h};
    for(int locale=0;locale<2;locale++) {
        CK(setlocale(LC_CTYPE,locale?"C.UTF-8":"C")!=NULL);
        for(size_t id=0;id<sizeof inputs/sizeof *inputs;id++)
            for(int byte=0;byte<2;byte++)
                for(int n=low;n<=high;n++)one(locale,id,n,byte,inputs[id],lengths[id]);
    }
    return ferror(stdout)?1:0;
}
