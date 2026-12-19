#include <uchar.h>
#include <wchar.h>
#include <stdint.h>
#include <stdio.h>
#include <locale.h>
#include <string.h>
#include <errno.h>
#include <stdlib.h>
#define CHECK(x) do{if(!(x)){fprintf(stderr,"uchar discrepancy at %d scalar %x\n",__LINE__,at);return 1;}}while(0)
static unsigned at;
static uint64_t h=1469598103934665603ull;
static void fold(uint64_t v){h^=v;h*=1099511628211ull;}
static unsigned state(mbstate_t s){unsigned w;memcpy(&w,&s,4);return w;}
static mbstate_t fresh(void){mbstate_t s;unsigned w[2]={0,0x1968a377};memcpy(&s,w,sizeof s);return s;}
static int canary(mbstate_t s){unsigned w[2];memcpy(w,&s,8);return w[1]==0x1968a377;}
static int enc(unsigned c,unsigned char b[4]){
 if(c<128){b[0]=c;return 1;}if(c<2048){b[0]=192+c/64;b[1]=128+c%64;return 2;}
 if(c<65536){b[0]=224+c/4096;b[1]=128+(c/64)%64;b[2]=128+c%64;return 3;}
 b[0]=240+c/262144;b[1]=128+(c/4096)%64;b[2]=128+(c/64)%64;b[3]=128+c%64;return 4;
}
static uint32_t oracle_word(const unsigned char *b,int n,int used){
 if(!used)return 0;
 uint32_t t=b[0]==0xe0?0xb0000000:b[0]==0xed?0xd0000000:b[0]==0xf0?0xb8000000:b[0]==0xf4?0xd8000000:0xc0000000;
 unsigned v=b[0]&(n==2?31:n==3?15:7);
 uint32_t w=t|v|(n==4?0x030c0000u:n==3?0x03000000u:0u);
 for(int i=1;i<used;i++)w=(w<<6)|(b[i]&63);
 return w;
}
static int utf(void){CHECK(setlocale(LC_CTYPE,"C.UTF-8")!=NULL);
 for(at=0;at<=0x10ffff;at++){
  if(at>=0xd800&&at<0xe000)continue;
  unsigned char b[4]={0};int n=enc(at,b);char buf[8];memset(buf,0x7d,sizeof buf);
  mbstate_t out=fresh();char16_t v=at<65536?at:0xd7c0+at/1024;
  char16_t low=0xdc00+at%1024;errno=9;size_t z=c16rtomb(buf,v,&out);
  if(at>=65536){CHECK(z==0&&state(out)==(at&~1023u)&&buf[0]==0x7d);z=c16rtomb(buf,low,&out);}
  CHECK(z==(size_t)n&&!memcmp(b,buf,n)&&buf[n]==0x7d&&state(out)==0&&canary(out)&&errno==9);
  memset(buf,0x7d,sizeof buf);CHECK(c32rtomb(buf,at,&out)==(size_t)n&&!memcmp(buf,b,n)&&buf[n]==0x7d);
  for(int k=0;k<=n;k++){
   char16_t c=0xfeb1;char32_t s=0xdeadbeef;mbstate_t x=fresh(),y=fresh();
   size_t i=mbrtoc16(&c,(const char*)b,k,&x),j=mbrtoc32(&s,(const char*)b,k,&y);
   if(k<n){CHECK(i==(size_t)-2&&j==(size_t)-2&&c==0xfeb1&&s==0xdeadbeef&&state(x)==state(y));
     CHECK(k==0?state(x)==0:state(x)>=0x80000000u);CHECK(state(x)==oracle_word(b,n,k));fold(state(x));mbstate_t copy=x;x=copy;
     i=mbrtoc16(&c,(const char*)b+k,n-k,&x);j=mbrtoc32(&s,(const char*)b+k,n-k,&y);}
   size_t count=at==0?0:(size_t)(k<n?n-k:n);CHECK(i==count&&j==count&&c==v&&s==at&&state(y)==0&&canary(x)&&canary(y));
   if(at>=65536){CHECK(state(x)==low&&!mbsinit(&x));c=0;CHECK(mbrtoc16(&c,"",0,&x)==(size_t)-3&&c==low);}
   CHECK(mbsinit(&x)&&errno==9);
  }
  if((at&0xffff)==0xffff){printf("%06x %016llx\n",at,(unsigned long long)h);}
 }
 return 0;}
static int edges(void){
 unsigned char bytes[2];for(unsigned a=0;a<256;a++)for(unsigned b=0;b<256;b++){
  bytes[0]=a;bytes[1]=b;mbstate_t s=fresh(),t=fresh();char16_t z=0x1234;char32_t w=0x9876512;
  errno=0;size_t n=mbrtoc16(&z,(char*)bytes,2,&s);int e=errno;errno=0;size_t m=mbrtoc32(&w,(char*)bytes,2,&t);
  CHECK(e==errno&&m==n&&state(s)==state(t)&&canary(s)&&canary(t));fold((unsigned)n);fold(z);fold(w);fold(state(s));fold(e);
 }
 char b[8]={0};mbstate_t x=fresh();char16_t c=77;char32_t v=99;
 CHECK(mbrtoc16(NULL,"\xf0\x9f\x98\x80",4,&x)==4&&state(x)==0xde00);
 CHECK(mbrtoc16(&c,NULL,0,&x)==(size_t)-3&&c==77&&state(x)==0);
 CHECK(mbrtoc16(NULL,"\xf0",1,&x)==(size_t)-2);errno=0;CHECK(mbrtoc16(&c,NULL,99,&x)==(size_t)-1&&errno==EILSEQ&&state(x)==0);
 CHECK(c16rtomb(NULL,0xd800,&x)==1&&state(x)==0);CHECK(!c16rtomb(b,0xdbff,&x));errno=0;CHECK(c16rtomb(NULL,0,&x)==(size_t)-1&&errno==EILSEQ&&state(x)==0);
 CHECK(!c16rtomb(b,0xd800,&x));CHECK(c16rtomb(b,'a',&x)==(size_t)-1&&state(x)==0);
 CHECK(mbrtoc16(&c,"\xf0",1,NULL)==(size_t)-2&&mbrtoc32(&v,"A",1,NULL)==1&&v=='A');
 CHECK(mbrtoc16(&c,"\x9f\x98\x80",3,NULL)==3&&c==0xd83d&&mbrtoc16(&c,"",0,NULL)==(size_t)-3&&c==0xde00);
 CHECK(setlocale(LC_CTYPE,"C")!=NULL);
 for(at=0;at<256;at++){char ch=(char)at;b[0]=0x7d;unsigned cv=(at<128?at:0xdf00+at);
 CHECK(mbrtoc16(&c,&ch,1,&x)==(at?1u:0u)&&c==cv&&c16rtomb(b,c,&x)==1&&(unsigned char)b[0]==at);
 CHECK(mbrtoc32(&v,&ch,1,&x)==(at?1u:0u)&&v==cv&&c32rtomb(b,v,&x)==1&&(unsigned char)b[0]==at);}
 printf("exact scalar/byte and restart-state records: %016llx\n",(unsigned long long)h);return 0;}
int main(void){_Static_assert(sizeof(mbstate_t)==8&&sizeof(char16_t)==2&&sizeof(char32_t)==4,"x86_64 C11");return utf()||edges();}
