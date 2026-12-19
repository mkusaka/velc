#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <limits.h>
#include <time.h>

enum { count = 2048, reps = 512 };
static int ints[count];
static long longs[count];
static long long llongs[count];

static uint64_t step(uint64_t *x)
{
    uint64_t s=*x;
    s^=s<<13; s^=s>>7; s^=s<<17;
    return *x=s;
}
static unsigned first(uint64_t word,unsigned width)
{
    for(unsigned k=0;k<width;k++)
        if(((word>>k)&1)!=0)return k+1;
    return 0;
}
static int ticks(uint64_t *out)
{
    struct timespec t;
    if(clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t))return 0;
    *out=(uint64_t)t.tv_sec*1000000000+(uint64_t)t.tv_nsec;
    return 1;
}

#define VERIFY(fn, vals)                                                       \
    for(unsigned i=0;i<count;i++){                                              \
        int r=fn(vals[i]);                                                     \
        if(r<0||(unsigned)r!=expect[i])return 2;                                 \
        observed=observed*UINT64_C(0x100000001b3)+(unsigned)r+(i&15);             \
    }
#define RUN(fn, vals)                                                          \
    for(unsigned k=0;k<reps;k++)                                                \
        for(unsigned i=0;i<count;i++)sum+=(unsigned)fn(vals[i]);

int main(int argc,char **argv)
{
    _Static_assert(CHAR_BIT==8 && sizeof(int)==4 && sizeof(long)==8 &&
                   sizeof(long long)==8,"Linux x86-64 LP64");
    if(argc!=3||argv[1][0]<'0'||argv[1][0]>'2'||
        argv[2][0]<'0'||argv[2][0]>'4')return 1;
    unsigned lane=(unsigned)(argv[1][0]-'0'), mode=(unsigned)(argv[2][0]-'0');
    unsigned width=lane?64:32;
    uint64_t state=UINT64_C(0x8c6e305fed7b491d)^(uint64_t)(mode*97+lane);
    uint64_t oracle=UINT64_C(0xcbf29ce484222325), observed=oracle, expected_sum=0;
    unsigned expect[count];
    for(unsigned i=0;i<count;i++){
        uint64_t random=step(&state);
        unsigned tail=(unsigned)(random>>57)&7;
        uint64_t word;
        switch(mode){
        case 0: word=0;break;
        case 1: word=random;break;
        case 2: word=random|1;break;
        case 3: word=(random|1)<<(1+tail);break;
        default: word=(random|1)<<(width-8+tail);break;
        }
        if(width==32)word=(uint32_t)word;
        uint32_t u32=(uint32_t)word;
        memcpy(&ints[i],&u32,sizeof u32);
        memcpy(&longs[i],&word,sizeof word);
        memcpy(&llongs[i],&word,sizeof word);
        expect[i]=first(word,width);
        expected_sum+=expect[i];
        oracle=oracle*UINT64_C(0x100000001b3)+expect[i]+(i&15);
    }
    if(lane==0){VERIFY(ffs,ints);}
    else if(lane==1){VERIFY(ffsl,longs);}
    else {VERIFY(ffsll,llongs);}
    if(oracle!=observed)return 3;
    uint64_t begin,end,sum=0;
    if(!ticks(&begin))return 4;
    if(lane==0){RUN(ffs,ints);}
    else if(lane==1){RUN(ffsl,longs);}
    else {RUN(ffsll,llongs);}
    if(!ticks(&end)||end<begin||sum!=expected_sum*reps)return 5;
    printf("%llu %llu %llu %u\n",(unsigned long long)(end-begin),
           (unsigned long long)oracle,(unsigned long long)sum,count*reps);
    return 0;
}
