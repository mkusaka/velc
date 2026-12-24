#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

static void check(int ok,int line) {
    if(!ok){fprintf(stderr,"fixture line %d (errno %d)\n",line,errno);exit(1);}
}
#define CK(b) check((b),__LINE__)

static void one(int locale,int width,int count,int lead,int invalid) {
    static const wchar_t utf[]={0,'A',0xe9,0x20ac,0x1f600};
    size_t psz=(size_t)sysconf(_SC_PAGESIZE);
    size_t slots=(size_t)(count+lead+invalid+1);
    size_t used=sizeof(wchar_t)*slots;
    size_t body=((used+psz-1)/psz)*psz;
    CK(psz>=1024 && body>0);
    unsigned char *area=mmap(NULL,2*psz+body,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    CK(area!=MAP_FAILED && mprotect(area+psz,body,PROT_READ|PROT_WRITE)==0);
    wchar_t *s=(wchar_t *)(area+psz+body-used);
    for(int i=0;i<lead;i++)s[i]='b';
    const wchar_t c=locale?utf[width]:(width==1?'A':0xdfa9);
    for(int i=0;i<count;i++)s[lead+i]=c;
    if(invalid)s[count+lead]=0x110000;
    s[slots-1]=0;
    CK(mprotect(area+psz,body,PROT_READ)==0);

    int fd=memfd_create("fputws-scratch",MFD_CLOEXEC);
    CK(fd>=0);
    FILE *f=fdopen(fd,"w+");
    CK(f!=NULL);
    errno=61;
    int rc=fputws(s,f);
    int value_errno=errno, error=!!ferror(f), eof=!!feof(f);
    off_t pos=ftello(f);
    int fr=fflush(f);
    unsigned char output[4096];
    ssize_t len=pread(fd,output,sizeof output,0);
    CK(len>=0 && len<(ssize_t)sizeof output && fr==0);
    if(!invalid) {
        CK(rc>=0 && !error && !eof && len==count*(locale?width:1)+lead);
    } else {
        CK(rc==-1 && value_errno==EILSEQ && !eof);
    }
    printf("%d %d %d %d %d %d %d %d %d %lld %zd ",locale,width,count,lead,invalid,rc,value_errno,error,eof,(long long)pos,len);
    for(ssize_t i=0;i<len;i++)printf("%02x",output[i]);
    putchar('\n');
    CK(fclose(f)==0 && munmap(area,2*psz+body)==0);
}

int main(void) {
    for(int locale=0;locale<2;locale++) {
        CK(setlocale(LC_CTYPE,locale?"C.UTF-8":"C")!=NULL);
        for(int width=1;width<=(locale?4:2);width++) {
            int w=locale?width:1;
            int counts[]={0,1,1024/w-2,1024/w-1,1024/w,1024/w+1,1024/w+2,2048/w-1,2048/w,2048/w+1};
            for(size_t i=0;i<sizeof counts/sizeof counts[0];i++)
                for(int lead=0;lead<=3;lead++)
                    for(int invalid=0;invalid<=1;invalid++)one(locale,width,counts[i],lead,invalid);
        }
    }
    return ferror(stdout)?1:0;
}
