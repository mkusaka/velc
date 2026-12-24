#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <unistd.h>

extern int _IO_getc(FILE *);
extern int _IO_putc(int,FILE *);
extern int _IO_getc_unlocked(FILE *);
extern int _IO_putc_unlocked(int,FILE *);
extern int _IO_feof_unlocked(FILE *);
extern int _IO_ferror_unlocked(FILE *);

#define CHECK(x) do { if (!(x)) return __LINE__; } while (0)
#define PAIR(x,y,want) do {                                                    \
    __typeof__(&(x)) volatile a=&(x);                                         \
    __typeof__(&(x)) volatile b=&(y);                                         \
    CHECK((a==b)==(want));                                                    \
} while(0)

int main(int argc, char **argv)
{
    CHECK(argc==2);
    const int coaddr=argv[1][0]=='a';
    PAIR(clearerr,clearerr_unlocked,coaddr);
    PAIR(feof,feof_unlocked,coaddr);
    PAIR(ferror,ferror_unlocked,coaddr);
    PAIR(fflush,fflush_unlocked,coaddr);
    PAIR(fgets,fgets_unlocked,coaddr);
    PAIR(fileno,fileno_unlocked,coaddr);
    PAIR(fputs,fputs_unlocked,coaddr);
    PAIR(fread,fread_unlocked,coaddr);
    PAIR(fwrite,fwrite_unlocked,coaddr);
    PAIR(_IO_feof_unlocked,feof,1);
    PAIR(_IO_ferror_unlocked,ferror,1);
    PAIR(_IO_feof_unlocked,feof_unlocked,coaddr);
    PAIR(_IO_ferror_unlocked,ferror_unlocked,coaddr);
    PAIR(_IO_getc,getc,1);
    PAIR(_IO_putc,putc,1);
    PAIR(_IO_getc_unlocked,getc_unlocked,1);
    PAIR(_IO_putc_unlocked,putc_unlocked,1);
    PAIR(fgetc_unlocked,getc_unlocked,1);
    PAIR(fputc_unlocked,putc_unlocked,1);
    PAIR(fgetc,fgetc_unlocked,0);
    PAIR(fputc,fputc_unlocked,0);
    PAIR(getchar,getchar_unlocked,0);
    PAIR(putchar,putchar_unlocked,0);

    FILE *f=tmpfile();
    CHECK(f);
    /* A single owning thread covers recursion on live FILE values; no
       cross-thread wait or call dependent on lock timeout. */
    flockfile(f);
    CHECK(fileno_unlocked(f)>=0);
    CHECK(fputs_unlocked("line\n",f)==0);
    const unsigned char binary[]={0,0xb5,0xcc};
    CHECK(fwrite_unlocked(binary,1,sizeof binary,f)==sizeof binary);
    CHECK(putc_unlocked('?',f)=='?');
    CHECK(fflush_unlocked(f)==0 && !ferror_unlocked(f) && !feof_unlocked(f));
    CHECK(fseek(f,0,SEEK_SET)==0);
    char line[6];
    CHECK(fgets_unlocked(line,sizeof line,f)==line && !memcmp(line,"line\n",6));
    CHECK(fread_unlocked(line,1,sizeof binary,f)==sizeof binary && !memcmp(line,binary,sizeof binary));
    CHECK(getc_unlocked(f)=='?' && fgetc_unlocked(f)==EOF && feof_unlocked(f));
    clearerr_unlocked(f);
    CHECK(!feof_unlocked(f) && !ferror_unlocked(f));
    funlockfile(f);
    CHECK(fclose(f)==0);

    char read_only[]="z";
    f=fmemopen(read_only,sizeof read_only-1,"r");
    CHECK(f);
    flockfile(f);
    CHECK(fwrite_unlocked(binary,1,sizeof binary,f)==0 && ferror_unlocked(f));
    clearerr_unlocked(f);
    CHECK(!ferror_unlocked(f));
    funlockfile(f);
    CHECK(fclose(f)==0);
    puts("native stdio alias addresses and owned FILE effects passed");
    return 0;
}
