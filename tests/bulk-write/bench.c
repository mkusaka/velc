#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <unistd.h>
#include <time.h>
#include <string.h>

static unsigned char value[65536];
static uint64_t ns(void) {
    struct timespec t;
    if(clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t))exit(71);
    return (uint64_t)t.tv_sec*UINT64_C(1000000000)+(uint64_t)t.tv_nsec;
}
int main(int argc,char **argv) {
    if(argc!=3)return 2;
    size_t n=strtoul(argv[1],NULL,10);
    const size_t iters=strtoul(argv[2],NULL,10);
    if(n<1024||n>sizeof value||iters<1||iters>30000)return 3;
    FILE *f=tmpfile();
    if(!f)return 4;
    for(size_t i=0;i<n;i++)value[i]=(unsigned char)((i*199u+7u)&255u);
    uint64_t t=ns();
    for(size_t i=0;i<iters;i++){
        if(fwrite("marker",1,6,f)!=6||fwrite(value,1,n,f)!=n)return 6;
        if((i&63)==63 && fseek(f,0,SEEK_SET))return 7;
    }
    if(fflush(f))return 8;
    uint64_t elapsed=ns()-t;
    if(fseek(f,0,SEEK_SET))return 9;
    unsigned digest=2166136261u;
    for(size_t i=0;i<64;i++){
        unsigned char probe[6];
        if(fread(probe,1,6,f)!=6||memcmp(probe,"marker",6))return 10;
        for(size_t j=0;j<6;j++)digest=(digest^probe[j])*16777619u;
        uint64_t window=0;
        for(size_t j=0;j<n;j++){
            int c=fgetc(f);
            if(c<0||(unsigned)c!=value[j])return 11;
            window+=(unsigned)c;
        }
        digest=(digest^(unsigned)window)*16777619u;
    }
    if(fclose(f))return 12;
    printf("%zu %llu %08x\n",n,(unsigned long long)elapsed,digest);
    return 0;
}
