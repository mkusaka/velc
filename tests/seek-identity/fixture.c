#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <unistd.h>
#include <errno.h>
#include <string.h>
#include <limits.h>

#define CHECK(x) do {if(!(x))return __LINE__;}while(0)
#define DISTINCT(x,y) do {                                                    \
    __typeof__(&(x)) volatile a=&(x), b=&(y);                                  \
    CHECK(a!=b);                                                              \
} while(0)

#ifdef PRIVATE_SEEK
extern int __fseeko(FILE *, off_t, int);
extern int __fseeko_unlocked(FILE *, off_t, int);
extern off_t __ftello(FILE *);
extern off_t __ftello_unlocked(FILE *);

static int private_seek(FILE *f)
{
    int (*volatile seek)(FILE *,off_t,int)=__fseeko;
    int (*volatile alias_seek)(FILE *,off_t,int)=fseeko;
    off_t (*volatile tell)(FILE *)=__ftello;
    off_t (*volatile alias_tell)(FILE *)=ftello;
    CHECK(seek==alias_seek && tell==alias_tell);
    DISTINCT(__fseeko,__fseeko_unlocked);
    DISTINCT(__ftello,__ftello_unlocked);
    CHECK(!__fseeko_unlocked(f,0,SEEK_SET) && __ftello_unlocked(f)==0);
    CHECK(fgetc(f)=='a' && ungetc('X',f)=='X' && __ftello_unlocked(f)==0);
    errno=0;
    CHECK(__fseeko_unlocked(f,0,99)==-1 && errno==EINVAL && __ftello_unlocked(f)==0);
    CHECK(fgetc(f)=='X');
    CHECK(!__fseeko(f,0,SEEK_CUR) && __ftello(f)==1 && fgetc(f)=='b');
    CHECK(!__fseeko_unlocked(f,0,SEEK_END) && fgetc(f)==EOF && feof(f));
    CHECK(!__fseeko_unlocked(f,0,SEEK_SET) && !feof(f) && __ftello_unlocked(f)==0);
    return 0;
}
#endif

int main(void)
{
    _Static_assert(sizeof(long)==8 && sizeof(off_t)==8,"Linux LP64 scope");
    DISTINCT(fseek,fseeko);
    DISTINCT(ftell,ftello);
    FILE *f=tmpfile();
    char cache[1032];
    CHECK(f && !setvbuf(f,cache,_IOFBF,sizeof cache));
    flockfile(f);
    CHECK(fwrite("abc\n",1,4,f)==4 && ftello(f)==4 && ftell(f)==4);
    const off_t far=(1L<<34)+13;
    CHECK(!fseek(f,far,SEEK_SET) && ftello(f)==far);
    CHECK(fputc('z',f)=='z' && ftell(f)==far+1 && ftello(f)==far+1);
    CHECK(!fseeko(f,-1,SEEK_CUR) && fgetc(f)=='z' && ftello(f)==far+1);
    CHECK(fgetc(f)==EOF && feof(f));
    errno=0;
    CHECK(fseeko(f,17,99)==-1 && errno==EINVAL && feof(f));
    errno=0;
    CHECK(fseek(f,17,99)==-1 && errno==EINVAL && ftell(f)==far+1);
    CHECK(!fseeko(f,0,SEEK_SET) && !feof(f));
    CHECK(fgetc(f)=='a' && fgetc(f)=='b' && ftello(f)==2);
    CHECK(ungetc('X',f)=='X' && ftell(f)==1);
    CHECK(!fseek(f,0,SEEK_CUR) && ftello(f)==1 && fgetc(f)=='b');
    CHECK(!fseeko(f,-1,SEEK_END) && ftell(f)==far && fgetc(f)=='z');
    rewind(f);
    CHECK(!feof(f) && !ferror(f) && ftello(f)==0);
    fpos_t pos;
    CHECK(fgetc(f)=='a' && !fgetpos(f,&pos) && fgetc(f)=='b');
    CHECK(!fsetpos(f,&pos) && ftell(f)==1 && fgetc(f)=='b');
#ifdef PRIVATE_SEEK
    CHECK(!private_seek(f));
#endif
    funlockfile(f);
    CHECK(!fclose(f));

    int p[2];
    CHECK(!pipe(p) && write(p[1],"qr",2)==2 && !close(p[1]));
    f=fdopen(p[0],"r");
    CHECK(f && fgetc(f)=='q' && !feof(f));
    errno=0; CHECK(ftell(f)==-1 && errno==ESPIPE);
    errno=0; CHECK(ftello(f)==-1 && errno==ESPIPE);
    errno=0; CHECK(fseek(f,0,SEEK_SET)==-1 && errno==ESPIPE);
    errno=0; CHECK(fseeko(f,0,SEEK_CUR)==-1 && errno==ESPIPE);
    CHECK(fgetc(f)=='r' && fgetc(f)==EOF && feof(f) && !ferror(f));
    CHECK(!fclose(f));
    puts("native distinct seek/tell ABI and shared stream-state effects passed");
    return 0;
}
