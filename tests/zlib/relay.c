#include <stddef.h>
#include <string.h>
#include "zlib.h"
static unsigned char input[49152], packed[52000], unpacked[49152];
int native_relay(void){
 for(unsigned i=0;i<sizeof input;i++) input[i]=(unsigned char)((31*i+i/57)%251);
 uLongf n=sizeof packed, m=sizeof unpacked;
 if(compress2(packed,&n,input,sizeof input,6)!=Z_OK || n==0 || n>=sizeof input) return 1;
 if(uncompress(unpacked,&m,packed,n)!=Z_OK || m!=sizeof input || memcmp(input,unpacked,m))return 2;
 return 0;
}
