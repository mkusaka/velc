#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
extern const char *__mo_lookup(const void*,size_t,const char*);
union catalog { uint32_t align; unsigned char bytes[4096]; };
static void word(unsigned char *p,uint32_t v,int be) {
    for(unsigned i=0;i<4;i++)p[be?3-i:i]=(unsigned char)(v>>(8*i));
}
static int check(int be,unsigned n){
    union catalog catalog={0}; unsigned char *p=catalog.bytes;
    unsigned os=28,ts=os+8*n,at=ts+8*n;
    unsigned expected[77]; char key[16];
    word(p,0x950412de,be);word(p+8,n,be);word(p+12,os,be);word(p+16,ts,be);
    for(unsigned i=0;i<n;i++){
        unsigned len=0;
        if(i){
            len=(unsigned)snprintf((char*)p+at,16,"key%03u",i*2);
            p[at+len+1]=(unsigned char)'P'; len+=2;
            p[at+len]=(unsigned char)0;
        }
        word(p+os+8*i,len,be);word(p+os+8*i+4,at,be);at+=len+1;
        expected[i]=at;
        unsigned a=(unsigned)snprintf((char*)p+at,16,"value%03u",i);
        memcpy(p+at+a+1,"plural",7);
        word(p+ts+8*i,a+7,be);word(p+ts+8*i+4,at,be);at+=a+8;
    }
    for(unsigned i=0;i<n;i++){
        if(i)snprintf(key,sizeof key,"key%03u",i*2);else key[0]=0;
        errno=EDOM;
        const char *r=__mo_lookup(p,at,key);
        if(r!=(const char*)p+expected[i]||errno!=EDOM)return 1;
        if(strncmp(r,"value",5)||strcmp(r+strlen(r)+1,"plural"))return 2;
        if(i){
            key[6]='P';key[7]=0;
            if(__mo_lookup(p,at,key)||errno!=EDOM)return 5;
            key[5]=0;
            if(__mo_lookup(p,at,key)||errno!=EDOM)return 6;
        }
        snprintf(key,sizeof key,"key%03u",i*2+1);
        if(__mo_lookup(p,at,key)||errno!=EDOM)return 3;
    }
    if(__mo_lookup(p,at,"absent")||__mo_lookup(p,at,"zzz")||errno!=EDOM)return 4;
    return 0;
}
int main(void){
    for(int e=0;e<=1;e++)for(unsigned n=1;n<=77;n++)if(check(e,n))return 1;
    puts("MO endian/hit/miss/plural pointers/errno PASS");
    return 0;
}
