#include <errno.h>
#include <fenv.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>
static const wchar_t *items[]={
 L"1.000000059604644775390625-",L"0x1.000001p0!",L"0x1.0000000000000002p63 ",
 L"0x1p-16445!",L"0xf.fffffffffffffffp+16380,",L"1e4933>",L"0.01",L"-0",
 L"1.234567890123456789e-39 ?",L"infinity!",L"NAN",L"+-1",L"1e+"};
int main(void){
 const int modes[]={FE_TONEAREST,FE_UPWARD,FE_DOWNWARD,FE_TOWARDZERO};
 for(unsigned j=0;j<sizeof modes/sizeof*modes;++j){
  if(fesetround(modes[j]))return 3;
  for(unsigned i=0;i<sizeof items/sizeof*items;++i)
   for(int w=0;w<2;++w)
    for(int k=0;k<3;++k){
     if(feclearexcept(FE_ALL_EXCEPT))return 4;
     errno=37;
     float f=-7;
     double d=-7;
     long double x=-7;
     int n=-17,ret;
     unsigned char result[10]={0};
     if(k==0){
       ret=swscanf(items[i],w?L"%6f%n":L"%f%n",&f,&n);
       memcpy(result,&f,4);
     }else if(k==1){
       ret=swscanf(items[i],w?L"%6lf%n":L"%lf%n",&d,&n);
       memcpy(result,&d,8);
     }else{
       ret=swscanf(items[i],w?L"%6Lf%n":L"%Lf%n",&x,&n);
       memcpy(result,&x,10);
     }
     int e=errno, flags=fetestexcept(FE_ALL_EXCEPT);
     printf("%u %u %d %d %d %d %d %d ",j,i,w,k,ret,n,e,flags);
     for(unsigned z=0;z<10;++z)printf("%02x",result[z]);
     putchar(10);
   }
 }
}
