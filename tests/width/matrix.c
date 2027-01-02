#define _GNU_SOURCE
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>
#include <errno.h>
static uint32_t state=0xdac51317u;
static uint32_t next(void){
    state^=state<<13;
    state^=state>>17;
    return state^=state<<5;
}
static int observation(uint32_t x){
    errno=87;
    int r=wcwidth((wchar_t)x);
    return r>=-1 && r<=2 && errno==87 && putchar(r+1)!=EOF;
}
static int row(wchar_t *p,size_t n){
    errno=97;
    int v=wcswidth(p,n);
    return errno==97 && fwrite(&v,sizeof(v),1,stdout)==1;
}
int main(void){
    size_t page=(size_t)sysconf(_SC_PAGESIZE);
    if(page<4096 || page%sizeof(wchar_t))return 1;
    char *mem=mmap(0,3*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED || mprotect(mem+page,page,PROT_READ|PROT_WRITE))return 2;
    wchar_t *begin=(wchar_t *)(mem+page), *end=(wchar_t *)(mem+2*page);
    for(unsigned loc=0;loc<2;loc++){
        if(!setlocale(LC_ALL,loc?"C.UTF-8":"C"))return 3;
        for(uint32_t c=0;c<=0x10ffff;c++)if(!observation(c))return 4;
        for(uint32_t p=0;p<65536;p++)
            for(uint32_t j=0xfffd;j<=0xffff;j++)
                if(!observation(p*65536+j))return 5;
        for(unsigned i=0;i<65536;i++)if(!observation(next()))return 6;
        if(!row((wchar_t *)mem,0) || !row(end,0))return 7;
        errno=97;
        if(wcswidth(NULL,0)!=0 || errno!=97)return 7;
        *begin=L'\0';
        if(!row(begin,SIZE_MAX))return 8;
        for(size_t j=1;j<=128;j++){
            wchar_t *s=end-j;
            for(size_t k=0;k<j;k++){
                static const wchar_t sample[]={0x41,0x7f,0x300,0x4e00,0x1f600,0x10ffff,0x110001,0x40,0x00ad};
                s[k]=sample[next()%(sizeof(sample)/sizeof(*sample))];
            }
            if(!row(s,j) || !row(s,0))return 9;
            for(size_t k=0;k<j;k++)s[k]=k%2==0 ? 0x300 : 0x4e00;
            if(!row(s,j))return 10;
            s[j-1]=0;
            if(!row(s,SIZE_MAX) || !row(s,j))return 11;
            s[j-1]=0x1;
            if(!row(s,j))return 12;
        }
    }
    return munmap(mem,3*page)!=0;
}
