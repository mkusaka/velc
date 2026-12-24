/* Defined readable byte arrays only. Two distinct mismatches force earliest-lane
 * selection and include the extreme signed difference; no padding bytes. */
#define _BSD_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <stddef.h>
static _Alignas(64) unsigned char a[576],b[576];
int main(void) {
    static const unsigned widths[]={0,1,7,8,15,16,17,63,64,65,127,128,129,191,192,193,255,256,257,319,320,383,384,447,448,511,512};
    unsigned long count=0; uint64_t h=0;
    for(unsigned k=0;k<sizeof widths/sizeof *widths;k++){
        unsigned n=widths[k];
        for(unsigned align=0;align<8;align++){
            unsigned char *x=a+align,*y=b+(7*align)%16;
            for(unsigned pos=0;pos<=n;pos++) for(unsigned sign=0;sign<2;sign++){
                for(unsigned j=0;j<n;j++) x[j]=y[j]=(unsigned char)(j*19+pos+align);
                int expected=0;
                if(pos<n){
                    x[pos]=(unsigned char)(sign?255:0);y[pos]=(unsigned char)(255-x[pos]);expected=(int)x[pos]-(int)y[pos];
                    if(pos+1<n){x[n-1]=y[pos];y[n-1]=x[pos];}
                }
                if(memcmp(x,y,n)!=expected || bcmp(x,y,n)!=expected ||
                   memcmp(y,x,n)!=-expected || bcmp(x,x,n)!=0) return 2;
                count++;h=h*UINT64_C(1099511628211)+(uint32_t)expected+n+align+sign;
            }
        }
    }
    printf("%lu %llx\n",count,(unsigned long long)h);
    return 0;
}
