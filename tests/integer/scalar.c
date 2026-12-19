#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <strings.h>
typedef void (*generic_fn)(void);
static generic_fn volatile ids[]={
    (generic_fn)(labs),(generic_fn)(llabs),(generic_fn)(imaxabs),
    (generic_fn)(ldiv),(generic_fn)(lldiv),(generic_fn)(imaxdiv),
    (generic_fn)(ffsl),(generic_fn)(ffsll),
};
static unsigned first_bit(uint64_t x) {
    if (!x) return 0;
    unsigned k=1;while((x&1)==0){x/=2;++k;}return k;
}
static int result_ok(int64_t n,int64_t d,int64_t q,int64_t r) {
    __int128 wide=d;
    if(wide<0)wide=-wide;
    return (__int128)q*d+r==n && (__int128)r<wide && (__int128)r> -wide && (!r||(n<0)==(r<0));
}
static int sample(int64_t n,int64_t d) {
    errno=EDOM;
    const unsigned k=first_bit((uint64_t)n);
    if((unsigned)ffsl((long)n)!=k || (unsigned)ffsll((long long)n)!=k ||
       (unsigned)ffs((int)n)!=first_bit((uint32_t)n))return 1;
    if(n!=INT64_MIN){
        int64_t want=n<0?-n:n;
        if(labs((long)n)!=want||llabs((long long)n)!=want||imaxabs((intmax_t)n)!=want)return 2;
    }
    if(d && !(n==INT64_MIN && d==-1)){
        ldiv_t a=ldiv((long)n,(long)d);lldiv_t b=lldiv((long long)n,(long long)d);imaxdiv_t c=imaxdiv(n,d);
        if(!result_ok(n,d,a.quot,a.rem) || !result_ok(n,d,b.quot,b.rem) || !result_ok(n,d,c.quot,c.rem))return 3;
    }
    int x=(int)n,y=(int)d;
    if(y && !(x==INT_MIN && y==-1)){div_t pair=div(x,y);if(!result_ok(x,y,pair.quot,pair.rem))return 4;}
    return errno!=EDOM;
}
int main(void) {
    for(unsigned i=0;i<sizeof(ids)/sizeof(ids[0]);i++)
        for(unsigned j=0;j<i;j++)if(ids[i]==ids[j])return 8;
    const int64_t e[]={0,1,-1,INT_MIN,INT_MAX,INT64_MIN,INT64_MIN+1,INT64_MAX,-233,54};
    unsigned count=0;
    for(unsigned i=0;i<10;i++)for(unsigned j=0;j<10;j++){if(sample(e[i],e[j]))return 9;count++;}
    for(unsigned i=0;i<64;i++){uint64_t a=UINT64_C(1)<<i;if(sample((int64_t)a,3)||sample((int64_t)(0-a),-3))return 10;count+=2;}
    uint64_t v=UINT64_C(115172087);
    for(unsigned i=0;i<65536;i++){
        v=v*UINT64_C(6364136223846793005)+1;int64_t x=(int64_t)v;
        v=v*UINT64_C(6364136223846793005)+1;int64_t y=(int64_t)v;
        if(sample(x,y)||sample(x,(int16_t)y))return 11;
        count+=2;
    }
    printf("PASS scalar ABI: %u inputs, distinct entries, signed division reconstruction and first-bit oracle\n",count);
    return 0;
}
