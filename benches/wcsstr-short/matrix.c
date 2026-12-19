#define _POSIX_C_SOURCE 200809L
#include <stdint.h>
#include <stdio.h>
#include <time.h>
#include <wchar.h>
enum { LONG=8192, MAX_NEEDLE=16 };
static wchar_t hay[LONG+1], needle[MAX_NEEDLE+1];
static wchar_t *(*volatile call_search)(const wchar_t *,const wchar_t *)=wcsstr;
static uint64_t clock_cpu(void)
{
    struct timespec t;
    if(clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t))return 0;
    return (uint64_t)t.tv_sec*1000000000+(uint64_t)t.tv_nsec;
}
static wchar_t *oracle(size_t n,size_t m)
{
    if(m>n)return NULL;
    for(size_t j=0;j<=n-m;j++){
        size_t k=0;
        while(k<m&&hay[j+k]==needle[k])k++;
        if(k==m)return hay+j;
    }
    return NULL;
}
int main(int argc,char **argv)
{
    if(argc!=2 || argv[1][0]<'0'||argv[1][0]>'9')return 1;
    unsigned mode=(unsigned)(argv[1][0]-'0');
    const unsigned lengths[]={32,LONG,32,LONG,LONG,LONG,LONG,LONG,LONG,16};
    const unsigned needle_n[]={2,3,3,3,4,4,8,16,1,8};
    unsigned n=lengths[mode], m=needle_n[mode];
    int repetitive=mode==5||mode==6||mode==7||mode==9;
    for(unsigned i=0;i<n;i++)hay[i]=(wchar_t)(repetitive?L'a':L'c'+i%13);
    for(unsigned i=0;i<m;i++)needle[i]=(wchar_t)(repetitive?L'a':0x3040+i);
    if(repetitive)needle[m-1]=L'b';
    unsigned at=n;
    if(mode==0||mode==1||mode==8)at=0;
    if(mode==4||mode==5||mode==7||mode==9)at=n-m;
    if(at<n)for(unsigned k=0;k<m;k++)hay[at+k]=needle[k];
    hay[n]=0; needle[m]=0;
    wchar_t *want=oracle(n,m);
    if(call_search(hay,needle)!=want)return 2;
    unsigned reps=n<=32?131072u:2048u;
    unsigned same=0;
    uint64_t t=clock_cpu();
    for(unsigned i=0;i<reps;i++)same+=call_search(hay,needle)==want;
    uint64_t end=clock_cpu();
    if(!t||end<t||same!=reps)return 3;
    printf("%llu %u %ld\n",(unsigned long long)(end-t),same,want?(long)(want-hay):-1L);
    return 0;
}
