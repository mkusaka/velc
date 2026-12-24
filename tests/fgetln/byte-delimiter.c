#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <limits.h>
_Static_assert(UCHAR_MAX==255 && CHAR_MIN==-128, "signed-char Linux x86-64 profile");
int main(void)
{
    for (int mode=0;mode<4;mode++) {
        for (unsigned d=0;d<=UCHAR_MAX;d++) {
            unsigned char bytes[]={ (unsigned char)d, (unsigned char)(d^0x55),
                                    (unsigned char)d, (unsigned char)(d^0xaa) };
            FILE *f=tmpfile();
            if (!f)return 1;
            if (setvbuf(f,0,mode>=2?_IONBF:_IOFBF,BUFSIZ))return 2;
            if ((mode==1 && fputc(0x42,f)!=0x42)||
                fwrite(bytes,1,sizeof bytes,f)!=sizeof bytes||fflush(f)||fseek(f,0,SEEK_SET))return 3;
            if (mode==1 && fgetc(f)!=0x42)return 4;
            char *line=0;size_t cap=0;
            if (mode==3) { cap=16; line=malloc(cap); if (!line)return 7; }
            errno=0;
            ssize_t n=getdelim(&line,&cap,(int)d,f);
            int e=errno, eof=!!feof(f), error=!!ferror(f);
            long at=ftell(f);
            int next=fgetc(f);
            long after=ftell(f);
            if (n<1 || n>4 || !line || line[n]!=0)return 5;
            printf("%d %02x %ld %ld %ld %d %d %d %d ",mode,d,(long)n,at,after,next,eof,error,e);
            for (ssize_t i=0;i<n;i++) printf("%02x",(unsigned char)line[i]);
            puts("");
            free(line);
            if(fclose(f))return 6;
        }
    }
    return 0;
}
