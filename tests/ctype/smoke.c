#define _GNU_SOURCE
#include "ctype.h"
#include <locale.h>
#include <unistd.h>
int main(void){
  int (*f[])(int)={isalnum,isalpha,isascii,isblank,iscntrl,isdigit,isgraph,islower,isprint,ispunct,isspace,isupper,isxdigit,tolower,toupper,toascii};
  int out[257];
  for(unsigned i=0;i<sizeof(f)/sizeof(*f);i++){
    for(int c=-1;c<256;c++)out[c+1]=f[i](c);
    if(write(1,out,sizeof out)!=(ssize_t)sizeof out)return 12;
  }
  int (*fl[])(int,locale_t)={isalnum_l,isalpha_l,isblank_l,iscntrl_l,isdigit_l,isgraph_l,islower_l,isprint_l,ispunct_l,isspace_l,isupper_l,isxdigit_l,tolower_l,toupper_l};
  const char *names[]={"C","C.UTF-8"};
  for(unsigned j=0;j<sizeof(names)/sizeof(*names);j++){
    locale_t l=newlocale(LC_CTYPE_MASK,names[j],0);
    if(!l)return 13;
    for(unsigned i=0;i<sizeof(fl)/sizeof(*fl);i++){
      for(int c=-1;c<256;c++)out[c+1]=fl[i](c,l);
      if(write(1,out,sizeof out)!=(ssize_t)sizeof out)return 14;
    }
    freelocale(l);
  }
  return 0;
}
