#include <math.h>
#include <stdint.h>
#include <errno.h>
#include <stdio.h>
typedef union {long double v;struct {uint64_t m;uint16_t e;} raw;} LD;
typedef struct {uint64_t m;uint32_t mx;uint16_t e,sw,cw,error;uint32_t spare;} Row;
_Static_assert(sizeof(Row)==24,"raw record");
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
    uint64_t s=0x1be0e4f93c503af6ull,J=1ull<<63;
#ifndef ORACLE
    Row buf[1024];unsigned at=0;
#endif
    for(unsigned r=0;r<4;r++)for(unsigned p=0;p<3;p++)for(unsigned i=0;i<40000;i++){
        uint64_t a=next(&s),b=next(&s),c=next(&s),d=next(&s),e=next(&s),f=next(&s);
        LD x=sample(a,b,i%5?(a>>49):9),y=sample(c,d,i%3?(d>>49):9),z=sample(e,f,i%7?(f>>49):9);
        if(i%3==0){
            x=value(J|b,(x.raw.e&0x8000)|(0x3ff0+i%31));
            y=value(J|d,(y.raw.e&0x8000)|(0x3ff6+i%20));
        }
        if(i%11==0){x=value(J+(b%257),0x3fff);y=value(J|d,(y.raw.e&0x8000)|(0x4010+i%49));}
        if(i%13==0){x=value(J,0xbfff);y=value(J|(d%7)<<60,0x3fff+i%9);}
        if(i%17==0){x=value(J+(b%31),1);y=value(J+(d%31),0x3ffe);}
        const unsigned pc[]={0,2,3};
        unsigned short cw=(unsigned short)(0x007f|(pc[p]<<8)|(r<<10));
        unsigned initmx=0x1f80u|((i%11==0?r^3:r)<<13)|(i%17==0?0x8040u:0)|(i%23==0?0x3fu:0);
        _Alignas(16) unsigned fp[7]={cw,i%29==0?0x3fu:0,0xffff,0,0,0,0};
        LD out={0};unsigned short sw,after;unsigned mx;
        __asm__ volatile("fldenv %0;ldmxcsr %1"::"m"(fp),"m"(initmx):"memory","st","st(1)","st(2)","st(3)","st(4)","st(5)","st(6)","st(7)");
        errno=141;
        (void)z; out.v=powl(x.v,y.v);
        __asm__ volatile("fnstsw %0;fnstcw %1;stmxcsr %2":"=m"(sw),"=m"(after),"=m"(mx)::"memory");
#ifdef ORACLE
        if(p==2&&i%61==0)printf("%u %04x %016llx %04x %016llx %04x %016llx %04x %016llx\n",r,x.raw.e,(unsigned long long)x.raw.m,y.raw.e,(unsigned long long)y.raw.m,z.raw.e,(unsigned long long)z.raw.m,out.raw.e,(unsigned long long)out.raw.m);
#else
        buf[at++]=(Row){out.raw.m,mx,out.raw.e,sw,after,(uint16_t)errno,0};
        if(at==1024){if(fwrite(buf,sizeof(Row),at,stdout)!=at)return 2;at=0;}
#endif
    }
#ifdef ORACLE
    return 0;
#else
    return at&&fwrite(buf,sizeof(Row),at,stdout)!=at;
#endif
}
