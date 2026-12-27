#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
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

/* musl gives these nine names to the functions that lock. */
static FILE *shared;
static atomic_int number, started, ended;
static char bytes[8];
static void *use(void *p)
{
    (void)p;
    started=1;
    switch (number) {
    case 0: clearerr_unlocked(shared); break;
    case 1: feof_unlocked(shared); break;
    case 2: ferror_unlocked(shared); break;
    case 3: fflush_unlocked(shared); break;
    case 4: fgets_unlocked(bytes,2,shared); break;
    case 5: fileno_unlocked(shared); break;
    case 6: fputs_unlocked("x",shared); break;
    case 7: if (fread_unlocked(bytes,1,1,shared)>1) return p; break;
    case 8: if (fwrite_unlocked("x",1,1,shared)>1) return p; break;
    }
    ended=1;
    return 0;
}
static int waits(void)
{
    CHECK((shared=tmpfile()));
    for (number=0; number<9; number++) {
        pthread_t t;
        started=ended=0;
        flockfile(shared);
        CHECK(!pthread_create(&t,0,use,0));
        while (!started) usleep(100);
        usleep(20000);
        CHECK(!ended);
        funlockfile(shared);
        CHECK(!pthread_join(t,0) && ended);
        rewind(shared);
    }
    CHECK(!fclose(shared));
    return 0;
}

int main(void)
{
    PAIR(clearerr,clearerr_unlocked,1);
    PAIR(feof,feof_unlocked,1);
    PAIR(ferror,ferror_unlocked,1);
    PAIR(fflush,fflush_unlocked,1);
    PAIR(fgets,fgets_unlocked,1);
    PAIR(fileno,fileno_unlocked,1);
    PAIR(fputs,fputs_unlocked,1);
    PAIR(fread,fread_unlocked,1);
    PAIR(fwrite,fwrite_unlocked,1);
    PAIR(_IO_feof_unlocked,feof,1);
    PAIR(_IO_ferror_unlocked,ferror,1);
    PAIR(_IO_feof_unlocked,feof_unlocked,1);
    PAIR(_IO_ferror_unlocked,ferror_unlocked,1);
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
    /* The owner of the lock can use all of them. */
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
    CHECK(waits()==0);
    puts("native stdio alias addresses and owned FILE effects passed");
    return 0;
}
