#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <wchar.h>

_Static_assert(sizeof(wchar_t)==4&&sizeof(wchar_t*)==8,"LP64 wide ABI");
static wchar_t *srcend,*setend,*dstend;
static wchar_t **save;
static uint32_t seed=0x4e21a3d4;
static uint32_t rnd(void){seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;return seed;}
static const uint32_t alphabet[]={0x61,0x62,0x63,0x78,0x100,0x01000000,0x10001,
    0x10400,0x10ffff,0x10101000,0x7fffffff,0xffffffffU,0xff0000ffU,0x80000000U};
static const wchar_t *fixed[]={L"",L"a",L"abcdefg",L"aaabbbbcccxxx",L"xxxxxxxx",L"\x100\x100\x10001\x100",
    L"\x10400\x10400\x10400",L"\x01000000\x100\x10001\x01000000",L"abcxxxabc",
    L"\x10ffff\x10400\x10001",L"xaaxbaax",L"aabbxabba"};
static const wchar_t *delims[]={L"",L"a",L"ababa",L"cba",L"x",L"aaax",L"\x100\x01000000",
     L"\x10400\x10ffff",L"abcx",L"xx",L"\x01000000",L"\x10001\x10400x"};
static size_t input(wchar_t *p,unsigned i){
    if(i<300){const wchar_t *s=fixed[i%(sizeof fixed/sizeof *fixed)];size_t n=wcslen(s);memcpy(p,s,(n+1)*4);return n;}
    size_t n=rnd()%25;
    for(size_t j=0;j<n;j++)p[j]=(wchar_t)alphabet[rnd()%(sizeof alphabet/sizeof *alphabet)];
    p[n]=0;return n;
}
static void values(const wchar_t *v,size_t n){
    for(size_t j=0;j<n;j++)printf("%08x",(uint32_t)v[j]);
    puts("");
}
static unsigned span_model(const wchar_t *s,const wchar_t *set,int accept){
    unsigned k=0;
    while(s[k]){
        int present=0;
        for(unsigned j=0;set[j];j++)if(s[k]==set[j]){present=1;break;}
        if(accept!=present)break;
        k++;
    }
    return k;
}
static int cat_spans(void){
    for(unsigned id=0;id<1500;id++){
        wchar_t a[26],b[26];
        size_t n=input(a,id),m=input(b,id+7);
        wchar_t *s=srcend-n-1,*set=setend-m-1;
        memcpy(s,a,(n+1)*4);memcpy(set,b,(m+1)*4);
        wchar_t key=id%3==0?0:id%3==1?a[n/2]:(wchar_t)0x51515151;
        wchar_t *last=NULL;
        for(size_t j=0;j<=n;j++)if(a[j]==key)last=s+j;
        errno=79;
        if(wcsrchr(s,key)!=last||errno!=79)return 22;
        for(unsigned k=0;k<2;k++){
            const wchar_t *p=k?s:set;
            errno=79;
            size_t sp=wcsspn(s,p),cp=wcscspn(s,p);
            wchar_t *hit=wcspbrk(s,p);
            if(sp!=span_model(s,p,1)||cp!=span_model(s,p,0)||
                hit!=(s[cp]?s+cp:NULL)||errno!=79)return 10;
            printf("span %u %u %zu %zu %ld\n",id,k,sp,cp,hit?(long)(hit-s):-1L);
        }
        for(unsigned k=0;k<7;k++){
            size_t cap=(size_t[]){0,1,n? n-1:0,n,n+1,(size_t)-1,(size_t)-1}[k];
            size_t take=cap<n?cap:n,live=m+take+1,extra=(id%2)?3:0;
            // For limited cases omit the source NUL and end its bounded
            // window at the guard. Width zero does not permit a read.
            if(k<3&&cap<=n){
                s=srcend-take;
                memcpy(s,a,take*4);
            }else{
                s=srcend-n-1;
                memcpy(s,a,(n+1)*4);
            }
            wchar_t *d=dstend-live-extra;
            d[-1]=(wchar_t)0x7b737b73;
            for(size_t j=0;j<live+extra;j++)d[j]=(wchar_t)0x12121212;
            memcpy(d,b,(m+1)*4);
            errno=79;
            wchar_t *ret=k==6?wcscat(d,s):wcsncat(d,s,cap);
            if(ret!=d||errno!=79||d[-1]!=(wchar_t)0x7b737b73||memcmp(d,b,m*4)
                ||memcmp(d+m,a,take*4)||d[m+take]||memcmp(s,a,take*4))return 11;
            for(size_t j=live;j<live+extra;j++)if(d[j]!=(wchar_t)0x12121212)return 12;
            printf("cat %u %u %zu %zu ",id,k,m,take);values(d,live+extra);
        }
    }
    return 0;
}
static int tokenizer(void){
    for(unsigned id=0;id<850;id++){
        wchar_t a[26],model[26];
        size_t n=input(a,id);
        memcpy(model,a,(n+1)*4);
        wchar_t *s=dstend-n-1;
        s[-1]=(wchar_t)0x7b737b73;memcpy(s,a,(n+1)*4);
        const wchar_t *sets[]={delims[id%12],delims[(id+5)%12],delims[(id+10)%12]};
        *save=(wchar_t*)0;  // initial call never depends on this value.
        int alive=1;
        size_t mpos=0;
        for(unsigned phase=0;phase<5;phase++){
            const wchar_t *set=sets[phase%3];
            size_t dl=wcslen(set);
            wchar_t *setbuf=setend-dl-1;
            memcpy(setbuf,set,(dl+1)*4);
            ptrdiff_t exp=-1,nxt=-1;
            if(alive){
                mpos+=span_model(model+mpos,set,1);
                if(model[mpos]){
                    exp=(ptrdiff_t)mpos;
                    mpos+=span_model(model+mpos,set,0);
                    if(model[mpos]){model[mpos++]=0;nxt=(ptrdiff_t)mpos;}
                    else alive=0;
                }else alive=0;
            }
            errno=79;
            wchar_t *tok=wcstok(phase?NULL:s,setbuf,save);
            if((tok?tok-s:-1)!=exp||(*save?*save-s:-1)!=nxt||errno!=79||memcmp(s,model,(n+1)*4)
                ||s[-1]!=(wchar_t)0x7b737b73||memcmp(setbuf,set,(dl+1)*4))return 15;
            printf("token %u %u %ld %ld ",id,phase,(long)exp,(long)nxt);values(s,n+1);
        }
    }
    {
        wchar_t a[]=L"::a:bb", b[]=L"xx bb cc  ";
        wchar_t *s1,*s2;
        if(wcstok(a,L":",&s1)!=a+2||wcstok(b,L" ",&s2)!=b
            ||wcstok(0,L":",&s1)!=a+4||s1||wcstok(0,L" ",&s2)!=b+3
            ||wcstok(0,L" ",&s2)!=b+6||wcstok(0,L" ",&s2)||s2)return 16;
        // Restart ignores a nonnull previous continuation.
        wchar_t c[]=L"one two",d[]=L"x y";
        if(wcstok(c,L" ",&s1)!=c||wcstok(d,L" ",&s1)!=d||wcstok(0,L" ",&s1)!=d+2||s1)return 17;
    }
    return 0;
}
static int bounded_length(void){
    size_t (*volatile scan)(const wchar_t *,size_t)=wcsnlen;
    if(scan(NULL,0)||scan(srcend,0))return 18;
    for(size_t n=1;n<=65;n++){
        wchar_t *s=srcend-n;
        for(size_t j=0;j<n;j++)s[j]=(wchar_t)(UINT32_C(0x80000001)+j);
        if(scan(s,n)!=n||scan(s,n/2)!=n/2)return 19;
        s[n-1]=0;
        if(scan(s,SIZE_MAX)!=n-1)return 20;
        s[0]=0;
        if(scan(s,n)!=0)return 21;
    }
    return 0;
}
int main(void){
    enum { P=4096 };
    char *map=mmap(0,8*P,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(map==MAP_FAILED)return 1;
    for(unsigned k=1;k<8;k+=2)if(mprotect(map+k*P,P,PROT_NONE))return 2;
    srcend=(wchar_t *)(map+P);setend=(wchar_t *)(map+3*P);dstend=(wchar_t *)(map+5*P);
    save=(wchar_t **)(map+7*P)-1;
    int r=bounded_length();if(r)return r;
    r=cat_spans();return r?r:tokenizer();
}
