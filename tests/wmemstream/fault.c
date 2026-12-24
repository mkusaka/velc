#define _GNU_SOURCE 1
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>

static unsigned malloc_count, free_count, fail_at;
static int deny_realloc;
void *__real_malloc(size_t);
void __real_free(void *);
void *__real_realloc(void *,size_t);
void *__wrap_malloc(size_t n) {
    if (++malloc_count == fail_at) { errno=ENOMEM; return NULL; }
    return __real_malloc(n);
}
void __wrap_free(void *p) { if(p) ++free_count; __real_free(p); }
void *__wrap_realloc(void *p, size_t n) {
    if (deny_realloc) { errno=ENOMEM; return NULL; }
    return __real_realloc(p,n);
}
int main(void) {
    wchar_t sentinel = 36;
    for(unsigned i=1;i<=3;i++) {
        wchar_t *p=&sentinel;
        size_t z=44;
        malloc_count=free_count=0; fail_at=i;
        if(open_wmemstream(&p,&z)||p!=&sentinel||z!=44||errno!=ENOMEM||free_count!=i-1) return (int)i;
    }
    fail_at=0;
    wchar_t *p=NULL;
    size_t z=44;
    FILE *f=open_wmemstream(&p,&z);
    if(!f||!p||p[0]||z) return 4;
    wchar_t *initial=p;
    deny_realloc=1;
    if(fputwc(L'x',f)!=WEOF||errno!=ENOMEM||!ferror(f)||z||p!=initial||p[0]) return 5;
    deny_realloc=0;
    clearerr(f);
    if(fputwc(L'y',f)==WEOF||fclose(f)||z!=1||p[0]!=L'y'||p[1]) return 6;
    free(p); return 0;
}
