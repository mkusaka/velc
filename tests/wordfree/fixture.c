#include <errno.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <wordexp.h>

#ifdef __cplusplus
#define SA static_assert
#define ALIGN alignof
#else
#define SA _Static_assert
#define ALIGN _Alignof
#endif
SA(sizeof(wordexp_t)==24 && ALIGN(wordexp_t)==8, "LP64 wordexp_t");
SA(offsetof(wordexp_t,we_wordc)==0 && offsetof(wordexp_t,we_wordv)==8 &&
   offsetof(wordexp_t,we_offs)==16, "LP64 field offsets");
SA(WRDE_DOOFFS==1 && WRDE_APPEND==2 && WRDE_NOCMD==4 && WRDE_REUSE==8 &&
   WRDE_SHOWERR==16 && WRDE_UNDEF==32, "input flags");
SA(WRDE_NOSYS==-1 && WRDE_NOSPACE==1 && WRDE_BADCHAR==2 && WRDE_BADVAL==3 &&
   WRDE_CMDSUB==4 && WRDE_SYNTAX==5, "statuses");

void trace_start(char **v, size_t off, size_t count);
int trace_finish(void);

static int run(size_t offset, size_t count)
{
    struct { uintptr_t pre; wordexp_t w; uintptr_t post; } r={7,{count,0,offset},11};
    char **v=(char **)calloc(offset+count+1,sizeof *v);
    if(!v) return 1;
    for(size_t i=0;i<count;i++) {
        v[offset+i]=(char *)malloc(i+1);
        if(!v[offset+i]) return 2;
        v[offset+i][0]=0;
    }
    r.w.we_wordv=v;
    trace_start(v,offset,count);
    errno=EINTR;
    wordfree(&r.w);
    if(errno!=EINTR || !trace_finish() || r.w.we_wordv || r.w.we_wordc ||
       r.w.we_offs!=offset || r.pre!=7 || r.post!=11) return 3;
    // A NULL vector is valid and must not reset an independent count.
    r.w.we_wordc=57;
    trace_start(0,0,0);
    errno=EDOM;
    wordfree(&r.w);
    if(errno!=EDOM || !trace_finish() || r.w.we_wordv || r.w.we_wordc!=57 ||
       r.w.we_offs!=offset || r.pre!=7 || r.post!=11) return 4;
    return 0;
}
int main(void)
{
    for(size_t i=0;i<7;i++)
        for(size_t j=0;j<17;j++)
            if(run(i,j)) return 1;
    puts("PASS wordfree 119 vectors and NULL controls");
    return 0;
}
