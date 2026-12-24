#define _GNU_SOURCE
#include "ctype.h"
#include <unistd.h>
int main(void){
  int (*f[])(int)={isalnum,isalpha,isascii,isblank,iscntrl,isdigit,isgraph,islower,isprint,ispunct,isspace,isupper,isxdigit,tolower,toupper,toascii};
  int out[257];
  for(unsigned i=0;i<sizeof(f)/sizeof(*f);i++){
    for(int c=-1;c<256;c++)out[c+1]=f[i](c);
    if(write(1,out,sizeof out)!=(ssize_t)sizeof out)return 12;
  }
  return 0;
}
