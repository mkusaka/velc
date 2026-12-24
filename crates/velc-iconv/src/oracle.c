#include <iconv.h>
#include <stdint.h>
#include <stdio.h>
int main(void) {
 const unsigned pages[]={2,4,5,9,10,13,14,15,16};
 for(unsigned p=0;p<sizeof(pages)/sizeof(*pages);++p){
  char name[20];snprintf(name,sizeof(name),"iso-8859-%u",pages[p]);
  iconv_t cd=iconv_open("utf-32le",name);
  if(cd==(iconv_t)-1)return 1;
  for(unsigned i=0;i<256;++i){
   unsigned char c=i;uint32_t value=0xffffffff;
   char *in=(char *)&c,*out=(char *)&value;size_t il=1,ol=4;
   size_t r=iconv(cd,&in,&il,&out,&ol);
   if(r!=(size_t)-1 && (il||ol||r))return 2;
   if(fwrite(&value,4,1,stdout)!=1)return 3;
  }
  if(iconv_close(cd))return 4;
 }
}
