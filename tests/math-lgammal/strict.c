#define _GNU_SOURCE
#include <math.h>
extern long double __lgammal_r(long double,int *);
#include <stdint.h>
#include <errno.h>
#include <stdio.h>
typedef union {long double v;struct {uint64_t m;uint16_t e;} raw;} LD;
typedef struct {uint64_t m;uint32_t mx;uint16_t e,sw,cw,error;int32_t sign; int32_t global; uint32_t pad;} Row;
_Static_assert(sizeof(Row)==32,"raw record");
static uint64_t next(uint64_t *s){uint64_t x=*s;x^=x<<13;x^=x>>7;x^=x<<17;return *s=x;}
static LD value(uint64_t m,unsigned e){return (LD){.raw={m,(uint16_t)e}};}
static LD sample(uint64_t u,uint64_t v,unsigned cat){
    uint64_t j=1ull<<63;unsigned sign=(u>>48)&0x8000u,e=u&0x7fff;
    switch(cat%10){
    case 0:return value(v>>1,sign);
    case 1:return value(0,sign);
    case 2:return value(j|(v%1024),sign|0x7fff);
    case 3:return value(j|(j>>1)|(v%1024),sign|0x7fff);
    case 4:return value(j|(v%1024),sign|1);
    case 5:return value(UINT64_MAX-(v%1024),sign|0x7ffe);
    case 6:return value(j|(v%1024),sign);
    default:return value(j|v,sign|(e&&e<0x7fff?e:0x3fff));
    }
}
int main(void){
    uint64_t s=0xf180eac3be404c21ull,J=1ull<<63;
#ifndef ORACLE
    Row buf[1024];unsigned at=0;
#endif
    for(unsigned r=0;r<4;r++)for(unsigned p=0;p<3;p++)for(unsigned i=0;i<13334;i++){
        uint64_t a=next(&s),b=next(&s);
        LD x=sample(a,b,i%5?(a>>49):9);
        if(i%3==0) x=value(J|b,(x.raw.e&0x8000)|(0x3ff9+i%17));
        if(i%13==0) x=value(J|((b%16)<<59),((i%2)<<15)|0x4001);
        if(i%17==0) x=value(0xd000000000000000ull+(b%31)-15,((i%2)<<15)|0x4002);
        if(i%19==0) x=value(0xdb6e8f5c28f5c28full+(b%31)-15,((i%2)<<15)|0x4009);
        if(i%31==0) x=value(0x8000000000000000ull+(b%33)-16,((i%2)<<15)|0x3ffa);
        if(i%37==0) x=value(b>>1,(x.raw.e&0x8000)|0x4020); /* Unsupported finite encoding. */
        for(unsigned op=0;op<3;op++) {
        const unsigned pc[]={0,2,3};
        unsigned short cw=(unsigned short)(0x007f|(pc[p]<<8)|(r<<10));
        unsigned initmx=0x1f80u|((i%11==0?r^3:r)<<13)|(i%17==0?0x8040u:0)|(i%23==0?0x3fu:0);
        _Alignas(16) unsigned fp[7]={cw,i%29==0?0x3fu:0,0xffff,0,0,0,0};
        LD out={0};unsigned short sw,after;unsigned mx;
        __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(fp),"m"(initmx):"memory","st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)");
        errno=141; *(volatile int *)&signgam=87;
        int sign=17;
        if (op==0) out.v=lgammal_r(x.v,&sign);
        else if(op==1) out.v=__lgammal_r(x.v,&sign);
        else {out.v=lgammal(x.v);sign=*(volatile int *)&signgam;}
        __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(after),"=m"(mx)::"memory");
#ifdef ORACLE
        if(op==0&&p==2&&i%29==0)printf("%u %04x %016llx %04x %016llx %d\n",r,x.raw.e,(unsigned long long)x.raw.m,out.raw.e,(unsigned long long)out.raw.m,sign);
#else
        buf[at++]=(Row){out.raw.m,mx,out.raw.e,sw,after,(uint16_t)errno,sign,*(volatile int *)&signgam,0};
        if(at==1024){if(fwrite(buf,sizeof(Row),at,stdout)!=at)return 2;at=0;}
#endif
        }
    }
#ifdef ORACLE
    return 0;
#else
    return at&&fwrite(buf,sizeof(Row),at,stdout)!=at;
#endif
}
