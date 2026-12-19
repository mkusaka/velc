#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

static void check(int ok, int line) {
    if (!ok) { fprintf(stderr, "fixture line %d (errno %d)\n", line, errno); exit(1); }
}
#define CK(expr) check((expr), __LINE__)

enum { SPARE = 16 };
struct guarded {
    unsigned char *page;
    unsigned char *storage;
    size_t bytes, page_size, right;
};

static struct guarded guard(size_t bytes, size_t right) {
    size_t n = (size_t)sysconf(_SC_PAGESIZE);
    CK(n >= 1024);
    unsigned char *p = mmap(NULL, 3*n, PROT_NONE, MAP_PRIVATE|MAP_ANONYMOUS, -1, 0);
    CK(p != MAP_FAILED);
    CK(mprotect(p+n,n,PROT_READ|PROT_WRITE)==0);
    memset(p+n,0xa5,n);
    return (struct guarded){p+n,p+2*n-right-bytes,bytes,n,right};
}

static void unguard(const struct guarded *g) {
    for (size_t i=1; i<=SPARE; i++) CK(g->storage[-(ptrdiff_t)i]==0xa5);
    for (size_t i=0; i<g->right; i++) CK(g->storage[g->bytes+i]==0xa5);
    CK(munmap(g->page-g->page_size,3*g->page_size)==0);
}

static void row(int kind, size_t cap, int where, int step, FILE *f, wint_t wc, int e) {
    int eof=!!feof(f), error=!!ferror(f);
    off_t pos=ftello(f);
    printf("%d %zu %d %d %08x %d %d %d %lld\n",
           kind,cap,where,step,(unsigned)wc,e,eof,error,(long long)pos);
}

static wint_t next(int kind, size_t cap, int where, int i, FILE *f) {
    errno=61; wint_t wc=fgetwc(f); int e=errno;
    row(kind,cap,where,i,f,wc,e);
    return wc;
}

static unsigned char *ascii(unsigned char *dst, int n) {
    while(n--) *dst++='A';
    return dst;
}

static void case_at(size_t cap, int lead, size_t right, int kind) {
    static const unsigned char two[]={0xc3,0x80};
    static const unsigned char three[]={0xe2,0x82,0xac};
    static const unsigned char four[]={0xf0,0x9f,0x98,0x80};
    static const unsigned char invalid[]={0xe2,'T'};
    static const unsigned char partial[]={0xf0,0x9f,0x98};
    const unsigned char *sets[]={two,three,four,invalid,partial};
    const size_t lengths[]={sizeof two,sizeof three,sizeof four,sizeof invalid,sizeof partial};
    const wint_t expected[]={0xc0,0x20ac,0x1f600,WEOF,WEOF};
    unsigned char input[64];
    unsigned char *p=ascii(input,lead);
    memcpy(p,sets[kind],lengths[kind]); p+=lengths[kind];
    if(kind<3){*p++='Y'; *p++='\n'; *p++='Q';}
    struct guarded g=guard(cap,right);
    FILE *f=fmemopen(input,(size_t)(p-input),"r");
    CK(f!=NULL && setvbuf(f,(char*)g.storage,_IOFBF,g.bytes)==0);
    for(int i=0;i<lead;i++) CK(next(kind,cap,lead,i,f)==L'A');
    CK(next(kind,cap,lead,lead,f)==expected[kind]);
    if(kind<3){
        /* All valid cases have room on the logical file position for this pushback. */
        errno=61; wint_t c=ungetwc(0x00e9,f); int e=errno;
        CK(c==0x00e9); row(kind,cap,lead,20,f,c,e);
        CK(next(kind,cap,lead,21,f)==0x00e9);
        wchar_t wide[7]={L'+',L'#',L'^',L'@',0};
        errno=61; wchar_t *r=fgetws(wide,7,f); e=errno;
        CK(r==wide&&wide[0]==L'Y'&&wide[1]==L'\n'&&wide[2]==0&&wide[3]==L'@');
        row(kind,cap,lead,22,f,(wint_t)wide[0],e);
        CK(next(kind,cap,lead,23,f)==L'Q');
        CK(next(kind,cap,lead,24,f)==WEOF && feof(f));
    } else if(kind==3) {
        CK(ferror(f));
        clearerr(f);
        CK(next(kind,cap,lead,21,f)==L'T');
        CK(next(kind,cap,lead,22,f)==WEOF && feof(f));
    } else {
        CK(ferror(f) && feof(f));
    }
    CK(fclose(f)==0);
    unguard(&g);
}

int main(void) {
    CK(setlocale(LC_CTYPE,"C.UTF-8")!=NULL);
    for(size_t cap=9;cap<=15;cap++)
        for(int lead=1;lead<=8;lead++)
            for(int kind=0;kind<5;kind++)
                case_at(cap,lead,((lead+kind)&1)?0:SPARE,kind);
    CK(setlocale(LC_CTYPE,"C")!=NULL);
    unsigned char buf[]={'M','\0','Q'};
    struct guarded g=guard(11,0);
    FILE *f=fmemopen(buf,sizeof buf,"r");
    CK(f && setvbuf(f,(char*)g.storage,_IOFBF,g.bytes)==0);
    CK(next(5,11,0,0,f)==L'M'); CK(next(5,11,0,1,f)==0);
    CK(next(5,11,0,2,f)==L'Q'); CK(next(5,11,0,3,f)==WEOF);
    CK(fclose(f)==0); unguard(&g);
    return ferror(stdout)?1:0;
}
