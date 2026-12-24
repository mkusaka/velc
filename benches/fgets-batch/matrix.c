#define _POSIX_C_SOURCE 200809L
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static unsigned char payload[1<<20];
static char line[sizeof payload+1];
static uint64_t ns(void)
{
    struct timespec t;
    if(clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t))exit(2);
    return (uint64_t)t.tv_sec*1000000000+(uint64_t)t.tv_nsec;
}
int main(int argc,char **argv)
{
    if(argc!=3)return 3;
    size_t n=0;
    for(const char *q=argv[1];*q;q++)n=n*10+(unsigned)(*q-'0');
    unsigned mode=(unsigned)(argv[2][0]-'0');
    if(n<2||n>sizeof payload||mode>1)return 4;
    /* Mode 0 has an explicit newline and spare room (except at max size);
       mode 1 fills exactly the bounded read budget and has no newline. */
    int cap=(int)(n+1+(mode==0&&n<sizeof payload?32:0));
    const size_t len=(sizeof payload/n)*n;
    for(size_t i=0;i<len;i++)payload[i]=(unsigned char)('a'+i%13);
    if(mode==0)for(size_t j=n-1;j<len;j+=n)payload[j]='\n';
    FILE *f=tmpfile();
    if(!f||fwrite(payload,1,len,f)!=len||fflush(f))return 5;
    uint64_t digest=0,total=0;
    for(unsigned k=0;k<16;k++){
        if(fseek(f,0,SEEK_SET))return 6;
        size_t off=0; uint64_t begin=ns();
        while(fgets(line,cap,f)){
            if(off+n>len||line[n])return 7;
            digest=digest*31+(unsigned char)line[n/2]+(unsigned char)line[n-1];
            if(k==0&&memcmp(line,payload+off,n))return 8;
            off+=n;
        }
        uint64_t end=ns();
        if(k)total+=end-begin;
        if(off!=len||!feof(f)||ferror(f)||ftell(f)!=(long)len)return 9;
    }
    if(fclose(f))return 10;
    printf("%llu %llu\n",(unsigned long long)total,(unsigned long long)digest);
}
