#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>

extern ssize_t __getdelim(char **restrict, size_t *restrict, int, FILE *restrict);
static uint32_t step(uint32_t *s)
{
    *s = *s * UINT32_C(1664525) + UINT32_C(1013904223);
    return *s >> 24;
}
static int record(unsigned test, FILE *f, char **p, size_t *cap, int d, int seek)
{
    errno=0;
    ssize_t n=test&1?getdelim(p,cap,d,f):__getdelim(p,cap,d,f);
    int err=errno, eof=!!feof(f), failed=!!ferror(f);
    unsigned long long digest=0;
    if(n>=0){
        if(!*p||*cap<=(size_t)n||(*p)[n])return -2;
        for(ssize_t i=0;i<n;i++)digest=digest*257+(unsigned char)(*p)[i];
    }
    printf("%u %ld %zu %d %d %d %ld %llu\n",test,(long)n,*cap,err,eof,failed,
           seek?ftell(f):-1,digest);
    return n>=0;
}
static int test(unsigned id, unsigned mode, int as_pipe, unsigned cap0)
{
    unsigned char data[1307];
    uint32_t s=UINT32_C(0x92a6f025)^(id*UINT32_C(0x127348d));
    size_t len=id%7==0?17+id%43:sizeof data;
    int d=0x80+(int)(step(&s)%128);
    for(size_t i=0;i<len;i++){
        unsigned q=step(&s);
        data[i]=q%17<4?(unsigned char)d:(unsigned char)q;
    }
    int io[2]={-1,-1};
    FILE *f;
    if(as_pipe){
        if(pipe(io)||write(io[1],data,len)!=(ssize_t)len||close(io[1]))return 1;
        f=fdopen(io[0],"r");
    }else f=tmpfile();
    const int modes[]={_IOFBF,_IOLBF,_IONBF};
    if(!f||setvbuf(f,0,modes[mode],BUFSIZ))return 2;
    if(!as_pipe&&(fwrite(data,1,len,f)!=len||fflush(f)||fseek(f,0,SEEK_SET)))return 3;
    for(unsigned i=0;i<(id&3);i++)if(fgetc(f)!=data[i])return 4;
    size_t cap=cap0;
    char *line=cap?malloc(cap):0;
    if(cap&&!line)return 5;
    int n, iter=0;
    do {
        n=record(id,f,&line,&cap,d,!as_pipe);
        if(++iter>(int)len+2)return 6;
    }while(n==1);
    if(n==-2||!feof(f)||ferror(f))return 7;
    free(line);
    return fclose(f)!=0;
}
static int would_block(void)
{
    int io[2];
    if(pipe2(io,O_NONBLOCK))return 8;
    FILE *f=fdopen(io[0],"r");
    if(!f)return 9;
    char *p=0;
    size_t cap=0;
    if(record(1000,f,&p,&cap,0xfe,0)!=0 || errno!=EAGAIN || !ferror(f)||feof(f))return 10;
    clearerr(f);
    const unsigned char bytes[]={0xfe,0,0xfe,0x42};
    if(write(io[1],bytes,sizeof bytes)!=(ssize_t)sizeof bytes||close(io[1]))return 11;
    int n;
    do { n=record(1000,f,&p,&cap,0xfe,0); } while(n==1);
    if(n==-2||!feof(f)||ferror(f))return 12;
    free(p);
    return fclose(f)!=0;
}
int main(void)
{
    const unsigned sizes[]={0,1,2,3,4,7,21,63,64,65,512,1023,1024,1308,4096};
    unsigned id=0;
    for(unsigned m=0;m<3;m++)
      for(int pipe=0;pipe<2;pipe++)
        for(unsigned j=0;j<sizeof sizes/sizeof sizes[0];j++){
            int r=test(id++,m,pipe,sizes[j]);
            if(r)return r;
        }
    return would_block();
}
