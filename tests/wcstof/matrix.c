#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <locale.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>
#include <wctype.h>
#include "../strtod/hex-once.h"

_Static_assert(sizeof(wchar_t)==4&&sizeof(long double)==16&&LDBL_MANT_DIG==64,"SysV x86_64 binary80");
struct Result { uint32_t id;uint8_t mode,which;uint16_t se;uint64_t mant;int32_t used,err,flags,reserved; };
_Static_assert(sizeof(struct Result)==32,"wire size");
static wchar_t *edge;
static char line[32768];
static const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
static locale_t locations[2];
static int both(const wchar_t *s, unsigned id, int kind) {
 struct Result data[8];
 for(unsigned a=0;a<4;a++)for(unsigned arm=0;arm<2;arm++){
  if(!uselocale(locations[arm])||fesetround(modes[a])||feclearexcept(FE_ALL_EXCEPT))return 2;
  errno=91;
  wchar_t *end=0;
  uint64_t mant=0;uint16_t se=0;
  wchar_t **ep=(kind>=4)?0:&end;
  if(kind%4==0){
   long double value=wcstold(s,ep);
   memcpy(&mant,&value,8);memcpy(&se,(unsigned char *)&value+8,2);
  }else if(kind%4==1){
   double value=wcstod(s,ep);
   memcpy(&mant,&value,8);
  }else{
   uint32_t b;
   float value=wcstof(s,ep);
   memcpy(&b,&value,4);mant=b;
  }
  int used=end?(int)(end-s):-1,err=errno,flags=fetestexcept(FE_ALL_EXCEPT);
  data[a*2+arm]=(struct Result){id,(uint8_t)a,(uint8_t)arm,se,mant,used,err,flags,0};
 }
 return write(1,data,sizeof data)!=(ssize_t)sizeof data?3:0;
}
static int lexical(void) {
 static const wchar_t *w[]={
  L"\t  +12.75@",L"\x3000\x2002" L"-0x1.8p+2-",L"\x1680\x2028" L"5.25e+",
  L"\x2003\x2029" L"NaN(payload9)\x3000",L"\x00a0" L"17",L"\x0085" L"17",L"\x200b" L"17",
  L"\x3000" L"foo",L"\x3000\x2003",L"\x202f" L"InfinitY!",L"\x205f" L"0x.",
  L"\xff11" L"2",L"1\xff12" L"3",L"1\x0660" L"5",L"0x\x00ff" L"1p0",
  L"1.5\x2003" L"0",L"1e\x2002" L"+5",L"nan(\xff09)",L"nan(X_Y)!",
  L" -0e+9999999999999999",L"\x2028" L"0x1.234p-4000",L"\x2029" L"1.125e4010",
  L"\x2029" L"1.125e-4050", L"nan(A\x1f600" L")",L"\x10ffff" L"2"
 };
 static const wchar_t raw[][8]={{-207,-206,'e','1',0},{-256,'2',0},{-224,'-','3',0},{'1','e',-207,0},
   {'0','x',-159,'p','0',0},{0x7fffffff,'3',0},{-1,'5','e','2',0}};
 unsigned id=0;
 for(unsigned k=0;k<sizeof w/sizeof *w+sizeof raw/sizeof *raw;k++){
  const wchar_t *src=k<sizeof w/sizeof *w?w[k]:raw[k-sizeof w/sizeof *w];
  size_t n=wcslen(src)+1;
  wchar_t *s=edge-n;
  memcpy(s,src,n*sizeof *s);
  for(int kind=0;kind<8;kind++)if(kind%4!=3){
   int r=both(s,id++,kind);if(r)return r;
  }
 }
 return 0;
}
int main(int argc,char **argv) {
 enum { LIMIT=32768, BYTES=LIMIT*4 };
 char *p=mmap(0,BYTES+4096,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(p==MAP_FAILED||mprotect(p+BYTES,4096,PROT_NONE))return 4;
 edge=(wchar_t *)(p+BYTES);
 locations[0]=newlocale(LC_ALL_MASK,"C",0);
 locations[1]=newlocale(LC_ALL_MASK,"C.UTF-8",0);
 if(!locations[0]||!locations[1])return 5;
 if(argc>1&&!strcmp(argv[1],"lexical"))return lexical();
 int kind=0;
 if(argc>1&&argv[1][0]=='d')kind=1;
 if(argc>1&&argv[1][0]=='f')kind=2;
 char b[4096];size_t total=0;unsigned id=0;ssize_t n;
 while((n=read(0,b,sizeof b))>0)for(ssize_t j=0;j<n;j++){
  if(b[j]!='\n'){
   if(total>=LIMIT-1)return 6;
   line[total++]=b[j];continue;
  }
  wchar_t *s=edge-total-1;
  for(size_t q=0;q<total;q++)s[q]=(unsigned char)line[q];
  s[total]=0;
  int r=both(s,id++,kind);if(r)return r;
  total=0;
 }
 return (n<0||total||id<100)?7:0;
}
