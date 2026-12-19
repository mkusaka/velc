#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>
#include <locale.h>

static unsigned n;
static wchar_t *edge;
static void compare(wchar_t *s, int b, int mode){
    struct Record {uint32_t test; int b,mode,k,err,pos; uint64_t value;};
    struct Record rs[6];
    for (int k=0;k<6;k++){
        wchar_t *p=0;
        wchar_t ** const dest=mode&1?0:&p;
        errno=91;
        uint64_t val;
        switch(k){
            case 0: val=(uint64_t)wcstol(s,dest,b);break;
            case 1: val=(uint64_t)wcstoll(s,dest,b);break;
            case 2: val=(uint64_t)wcstoimax(s,dest,b);break;
            case 3: val=(uint64_t)wcstoul(s,dest,b);break;
            case 4: val=(uint64_t)wcstoull(s,dest,b);break;
            default: val=(uint64_t)wcstoumax(s,dest,b);break;
        }
        int pos=mode&1 ? -2 : p ? (int)(p-s) : -1;
        rs[k]=(struct Record){n,b,mode,k,errno,pos,val};
    }
    if (write(1,rs,sizeof(rs))!=(ssize_t)sizeof(rs)) _Exit(9);
    n++;
}
static void row(const wchar_t *s,size_t len,int b,int mode){
    wchar_t *dest=edge-len-1;
    memcpy(dest,s,len*sizeof(*s));
    dest[len]=0;
    compare(dest,b,mode);
}
static wchar_t *number(wchar_t *end,__uint128_t v,int base,int negative,int upper,int pad){
    *--end = 0x2007;
    do {
        unsigned rem=0;
        __uint128_t q=0;
        for(int j=96;j>=0;j-=32){
            uint64_t lane=((uint64_t)rem<<32)|(uint32_t)(v>>j);
            q=(q<<32)|(uint32_t)(lane/(unsigned)base);
            rem=(unsigned)(lane%(unsigned)base);
        }
        int digit=(int)rem;
        v=q;
        *--end=(wchar_t)(digit<10 ? '0'+digit : (upper?'A':'a') + digit-10);
    } while(v);
    while(pad--) *--end=L'0';
    if(base==16){*--end=upper?L'X':L'x';*--end=L'0';}
    if(negative)*--end=L'-';
    *--end=0x85;
    *--end=L' ';
    return end;
}
static const wchar_t *const specials[]={
    L"",L"+",L"-",L"0",L"0x",L"0xg",L"0X",L"+0x",L"-0X", L"\t++1",L"0b1001", L"08",L"09",L"  +-2",
    L"123456789abcdefghijklmnopqrstuvwxyzABCDEF1234",L"0009000",L"\x85   -36", L"0X1",
    L" \x2028 -0X", L"\x3000 \x2029", L" \x2009 -0X27", L"z0", L"\xff19", L"\x66a", L"\x10ffff\x1234",
    L"1000000000000000000000000000000000000000000000000000000000000000000000000000000000001",
    L" \xa0 8", L"\x2007 9",L"\x202f 1",L"\x1680 2",L"\x180e 6",
};
int main(void){
    void *p=mmap(0,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (p==MAP_FAILED||mprotect((char *)p+4096,4096,PROT_NONE)) return 1;
    edge=(wchar_t *)((char *)p+4096);
    const char *locales[]={"C","C.UTF-8"};
    uint64_t seed=0x57eac094ade832ULL;
    for(int l=0;l<2;l++){
        if(!setlocale(LC_ALL,locales[l])) return 2;
        for(int b=-2;b<=38;b++){
            for(size_t j=0;j<sizeof(specials)/sizeof(*specials);j++)
                for(int no_end=0;no_end<2;no_end++) row(specials[j],wcslen(specials[j]),b,l*2+no_end);
            static const wchar_t wide[]={0x85,0xa0,0x1680,0x180e,0x1fff,0x2000,0x2001,0x2002,0x2003,0x2004,0x2005,
                0x2006,0x2007,0x2008,0x2009,0x200a,0x200b,0x2027,0x2028,0x2029,0x202a,0x202f,0x205f,0x2060,
                0x2fff,0x3000,0x3001,0xd800,0xff10,0x1d7ce,0x10ffff,0x110000,INT_MAX,INT_MIN+1,INT_MIN};
            for(size_t k=0;k<sizeof(wide)/sizeof(*wide);k++){
                wchar_t w[145];
                for(int j=0;j<145;j++) w[j]=L' ';
                w[0]=wide[k]; w[1]=L'1'; w[2]=L'2';
                row(w,3,b,l*2);
                w[0]=L'-';w[1]=L'0';w[2]=L'x';w[3]=wide[k];w[4]=L'8';
                row(w,5,b,l*2);
                for(int j=5;j<145;j++) w[j]=L'7';
                for(int j=55;j<=63;j+=4){
                    w[j]=wide[k];
                    row(w,145,b,l*2);
                    w[j]=L'7';
                }
            }
            for(int c=-512;c<1024;c++){
                if(!c) continue;
                wchar_t x[]={ (wchar_t)c,L'1',L'A',0x2008,L'F',0 };
                row(x,5,b,l*2);
                wchar_t y[]={ 0x2006,L'0',L'x',(wchar_t)c,L'7',L'F',0 };
                row(y,6,b,l*2);
            }
            for(size_t j=0;j<80;j++){
                wchar_t s[135];
                size_t len=(j*7+b+5)%132;
                for (size_t k=0;k<len;k++){
                    seed=(seed<<7)^(seed>>9)^(seed*0x15703ULL);
                    unsigned c=(unsigned)(seed&127);
                    s[k]=(wchar_t)(c<8?0x2000u+c:c<24?48+c%10:c<68?65+c%26:c<110?97+c%26:32+c%16);
                }
                row(s,len,b,l*2);
            }
            if(b==1 || b<0 || b>36) continue;
            const __uint128_t values[]={0,1,15,16,0x7fffffff,0x80000000ULL,INT64_MAX-1,INT64_MAX,(__uint128_t)1<<63,
                ((__uint128_t)1<<63)+1,UINT64_MAX-1,UINT64_MAX,(__uint128_t)UINT64_MAX+1,((__uint128_t)UINT64_MAX+1)*36+1};
            for(int neg=0;neg<2;neg++) for(int upper=0;upper<2;upper++) for(int pad=0;pad<2;pad++)
                for(size_t k=0;k<sizeof(values)/sizeof(*values);k++){
                    wchar_t buf[190],*end=buf+190;
                    wchar_t *s=number(end,values[k],b?b:10,neg,upper,pad*7);
                    row(s,(size_t)(end-s),b,l*2);
                }
        }
    }
    return 0;
}
