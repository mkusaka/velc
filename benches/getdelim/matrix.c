#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <errno.h>
static unsigned char payload[1<<20];
static uint64_t ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t)) exit(2);
    return (uint64_t)t.tv_sec*1000000000+t.tv_nsec;
}
int main(int argc,char **argv){
    if(argc!=3) return 3;
    size_t n=0; for(const char*q=argv[1];*q;q++) n=n*10+(unsigned)(*q-48);
    int mode=argv[2][0]-48;
    if(n<2||n>sizeof(payload)) return 4;
    size_t blocks=sizeof(payload)/n, len=n*blocks;
    unsigned char delim=mode==1?0xff:'\n';
    for(size_t i=0;i<len;i++)payload[i]=(unsigned char)('a'+i%13);
    if(mode!=2)for(size_t i=n-1;i<len;i+=n)payload[i]=delim;
    FILE*f=tmpfile(); if(!f||fwrite(payload,1,len,f)!=len||fflush(f))return 5;
    size_t cap=0; char *buf=0; ssize_t got;
    int rounds=16;uint64_t total=0,digest=0;
    for(int k=0;k<rounds;k++){
        if(fseek(f,0,SEEK_SET))return 6;
        size_t off=0; uint64_t before=ns();
        while((got=mode==0?getline(&buf,&cap,f):getdelim(&buf,&cap,delim,f))>0){
            if((size_t)got!=(mode==2?len:n)||buf[got])return 7;
            digest+=(unsigned char)buf[got/2]+(unsigned char)buf[got-1];
            off+=(size_t)got;
            if(k==0 && memcmp(buf,payload+off-got,got))return 8;
        }
        uint64_t after=ns();
        if(k)total+=after-before;
        if(off!=len||got!=-1||!feof(f)||ferror(f)||ftell(f)!=(long)len)return 9;
    }
    free(buf); if(fclose(f))return 10;
    printf("%llu %llu\n",(unsigned long long)total,(unsigned long long)digest);
}
