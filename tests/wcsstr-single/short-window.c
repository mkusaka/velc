#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <wchar.h>
#include <sys/mman.h>
#include <unistd.h>
static wchar_t *want(wchar_t *hay,const wchar_t*needle,unsigned n,unsigned m)
{
    if(m>n)return NULL;
    for(unsigned j=0;j<=n-m;j++){
        unsigned k=0;
        while(k<m&&hay[j+k]==needle[k])k++;
        if(k==m)return hay+j;
    }
    return NULL;
}
int main(void)
{
    long page=sysconf(_SC_PAGESIZE);
    if(page<1024 || page%(long)sizeof(wchar_t))return 1;
    char *maps[2];
    for(unsigned i=0;i<2;i++){
        maps[i]=mmap(NULL,(size_t)page*2,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
        if(maps[i]==MAP_FAILED||mprotect(maps[i]+page,(size_t)page,PROT_NONE))return 2;
    }
    uint64_t sum=0;
    unsigned done=0;
    for(unsigned n=0;n<=64;n++)for(unsigned m=2;m<=9;m++)for(unsigned shape=0;shape<8;shape++){
        wchar_t *hay=(wchar_t *)(maps[0]+page)-(n+1);
        wchar_t *needle=(wchar_t *)(maps[1]+page)-(m+1);
        for(unsigned i=0;i<n;i++)hay[i]=(shape<5)?L'a':((i&1)?'e':(wchar_t)0x30ab);
        for(unsigned i=0;i<m;i++)needle[i]=(shape<5)?L'a':((i&1)?'e':(wchar_t)0x30ab);
        if(shape!=0&&shape!=5)needle[m-1]=(wchar_t)0x30ac;
        if(m<=n && (shape==2||shape==3||shape==4||shape==7)){
            unsigned at=shape==2?0:(shape==3?n-m:(n-m)/2);
            for(unsigned i=0;i<m;i++)hay[at+i]=needle[i];
        }
        hay[n]=0;needle[m]=0;
        wchar_t *x=want(hay,needle,n,m);
        if(wcsstr(hay,needle)!=x||wcswcs(hay,needle)!=x)return 3;
        sum=sum*131+(x?(uint64_t)(x-hay)+1:0);
        done++;
    }
    for(unsigned i=0;i<2;i++)if(munmap(maps[i],(size_t)page*2))return 4;
    printf("%u %llu\n",done,(unsigned long long)sum);
    return 0;
}
