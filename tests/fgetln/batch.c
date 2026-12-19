#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <stdint.h>
#include <stddef.h>
static unsigned char payload[98306];
int main(void)
{
    for (size_t i=0;i<sizeof payload;i++) payload[i]=(i%79==0)?0:(unsigned char)(1+i%95);
    const size_t offsets[]={0,63,64,127,128,1023,1024,1025,32767,65536,98304};
    for (size_t i=0;i<sizeof offsets/sizeof *offsets;i++) payload[offsets[i]]=0x67;
    FILE *f=tmpfile();
    if (!f||fwrite(payload,1,sizeof payload,f)!=sizeof payload||fflush(f)||fseek(f,0,SEEK_SET))return 1;
    if (ungetc(0xb9,f)!=0xb9)return 2;
    char *line=0; size_t n=0,pos=0; uint64_t digest=0;
    for (size_t k=0;k<=sizeof offsets/sizeof *offsets;k++) {
        size_t end=k<sizeof offsets/sizeof *offsets?offsets[k]+1:sizeof payload;
        size_t pref=(k==0);
        ptrdiff_t got=getdelim(&line,&n,0x67,f);
        if (got!=(ptrdiff_t)(end-pos+pref)||line[got]||memcmp(line+pref,payload+pos,end-pos)||
            ftell(f)!=(long)end||(k==0&&(unsigned char)line[0]!=0xb9))return 3;
        for (ptrdiff_t i=0;i<got;i++)digest=digest*31+(unsigned char)line[i];
        pos=end;
    }
    if (!feof(f)||ferror(f)||getdelim(&line,&n,0x67,f)!=-1||ftell(f)!=(long)sizeof payload)return 4;
    free(line); if(fclose(f))return 5;
    printf("%llu\n",(unsigned long long)digest);
    return 0;
}
