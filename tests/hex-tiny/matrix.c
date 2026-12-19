#define _GNU_SOURCE 1
#include <fenv.h>
#include <stdio.h>
#include <wchar.h>
#include <string.h>
#include <float.h>
#include <errno.h>
#include <stdlib.h>
static const double v[]={0.,-0.,0x1p-1074,-0x1p-1074,0x1.ffffffffffffep-1023, DBL_MIN,0x1.0000000000001p-1022,1.5,1.9999999999999998,DBL_MAX};
static const long double w[]={0.L,-0.L,0x1p-16445L,-0x1p-16445L,0x1.fffffffffffffffcp-16383L,LDBL_MIN,0x1.0000000000000002p-16382L,1.5L,1.9999999999999999999L,LDBL_MAX};
int main(void){
 const int modes[]={FE_TONEAREST,FE_TOWARDZERO,FE_UPWARD,FE_DOWNWARD},prec[]={0,1,2,5,12,13,14,15,16,17,31,63,64,65,127,128,511};
 for(unsigned i=0;i<4;i++)for(unsigned j=0;j<sizeof prec/sizeof*prec;j++)for(unsigned k=0;k<10;k++)for(int type=0;type<2;type++)for(int wide=0;wide<3;wide++){
  char a[600];wchar_t z[600],*memory=NULL;size_t len=0;
  FILE *fp=wide==2?open_wmemstream(&memory,&len):NULL;
  if(wide==2&&!fp)return 2;
  fesetround(modes[i]);feclearexcept(FE_ALL_EXCEPT);errno=17;
  int n;
  if(wide==2)n=type?fwprintf(fp,L"%+#.*LA",prec[j],w[k]):fwprintf(fp,L"%+#.*A",prec[j],v[k]);
  else if(wide)n=type?swprintf(z,600,L"%+#.*LA",prec[j],w[k]):swprintf(z,600,L"%+#.*A",prec[j],v[k]);
  else n=type?snprintf(a,600,"%+#.*LA",prec[j],w[k]):snprintf(a,600,"%+#.*A",prec[j],v[k]);
  int e=errno,f=fetestexcept(FE_ALL_EXCEPT);
  if(n<0||n>=600)return 1;
  if(wide==2){if(fclose(fp)||len!=(size_t)n)return 3;for(int q=0;q<=n;q++)a[q]=(char)memory[q];free(memory);}
  else if(wide){for(int q=0;q<=n;q++)a[q]=(char)z[q];}
  printf("%u,%d,%u,%d,%d|%d|%d|%d|%s\n",i,prec[j],k,type,wide,n,e,f,a);
 }
}
