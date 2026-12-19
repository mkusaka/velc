#include <arpa/inet.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
/* Volatile loads prevent inference of identity from the spelling of the name. */
static uint16_t (*volatile to16)(uint16_t)=(htons), (*volatile from16)(uint16_t)=(ntohs);
static uint32_t (*volatile to32)(uint32_t)=(htonl), (*volatile from32)(uint32_t)=(ntohl);
static int check32(uint32_t x) {
    uint32_t y=to32(x); unsigned char image[4]; memcpy(image,&y,sizeof image);
    for (int j=0;j<4;j++) if (image[j]!=(unsigned char)(x>>(24-8*j))) return 1;
    return from32(y)!=x || from32(x)!=y;
}
int main(void) {
    if(to16==from16 || to32==from32) return 2;
    for (unsigned i=0;i<65536;i++) {
        uint16_t x=(uint16_t)i,y=to16(x); unsigned char image[2]; memcpy(image,&y,2);
        if(image[0]!=(unsigned char)(i>>8)||image[1]!=(unsigned char)i||from16(y)!=x||from16(x)!=y) return 3;
    }
    uint32_t state=0x436512deu;
    for(unsigned i=0;i<131072;i++) { state=state*1664525u+1013904223u; if(check32(state))return 4; }
    for(unsigned j=0;j<4;j++)for(unsigned i=0;i<256;i++)if(check32((uint32_t)i<<(j*8)))return 5;
    if(check32(0)||check32(UINT32_MAX))return 6;
    return puts("PASS byte-order actual storage: 65536 16-bit; 132098 32-bit; distinct call addresses")<0;
}
