#define _GNU_SOURCE 1
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { int key; unsigned index; uint64_t cookie; } Entry;
typedef struct { Entry *base; unsigned n; unsigned calls; unsigned bad; } Trace;
static Trace active;
static const uint64_t canary=UINT64_C(0x832808ad1d65e1e0);
static uint64_t cookie(unsigned i) { return canary ^ ((uint64_t)i*UINT64_C(0x9e3779b97f4a7c15)); }
static int compare_r(const void *a,const void *b,void *p) {
    Trace *t=p;
    uintptr_t lo=(uintptr_t)t->base, x=(uintptr_t)a-lo,y=(uintptr_t)b-lo;
    t->calls++;
    if (x>=sizeof(Entry)*t->n || y>=sizeof(Entry)*t->n || x%sizeof(Entry) || y%sizeof(Entry)) {
        t->bad=1;
        return 0;
    }
    const Entry *l=a,*r=b;
    return (l->key>r->key)-(l->key<r->key);
}
static int compare(const void *a,const void *b) { return compare_r(a,b,&active); }

static int one(unsigned n,unsigned shape,uint32_t seed,unsigned with_context,int check_bound) {
    struct { uint64_t pre; Entry rows[1024]; uint64_t post; } b;
    int original[1024]={0};
    unsigned char seen[1024]={0};
    memset(&b,0xa5,sizeof b);
    b.pre=b.post=canary;
    for (unsigned i=0;i<n;i++) {
        seed=seed*UINT32_C(1664525)+UINT32_C(1013904223);
        int key=(int)i;
        if (shape==1) key=(int)(n-i);
        else if (shape==2) key=(int)(seed>>3);
        else if (shape==3) key=(int)(seed>>29);
        else if (shape==4 && (i==n/2 || i==n/2+1)) key=(int)(n-i)+27;
        b.rows[i]=(Entry){key,i,cookie(i)};
        original[i]=key;
    }
    active=(Trace){b.rows,n,0,0};
    if (with_context) qsort_r(b.rows,n,sizeof(Entry),compare_r,&active);
    else qsort(b.rows,n,sizeof(Entry),compare);
    if (b.pre!=canary || b.post!=canary || active.bad) return 0;
    for (unsigned i=0;i<n;i++) {
        Entry z=b.rows[i];
        if (z.index>=n || seen[z.index] || z.cookie!=cookie(z.index) || z.key!=original[z.index]
            || (i && b.rows[i-1].key>z.key)) return 0;
        seen[z.index]=1;
    }
    for (const unsigned char *p=(const unsigned char *)b.rows+n*sizeof(Entry);
         p<(const unsigned char *)&b.post;p++) if (*p!=0xa5) return 0;
    if (check_bound) {
        unsigned cap=n<=1 ? 0 : n<=12 ? n*(n-1)/2 : 131*(n-1);
        if (active.calls>cap) return 0;
        if ((shape==1 && n<=12) && active.calls!=cap) return 0;
        if (n>=24 && shape<=1 && active.calls!=n-1) return 0;
    }
    return 1;
}
int main(int argc,char **argv) {
    (void)argv;
    const unsigned sizes[]={0,1,2,8,12,13,23,24,25,63,64,65,127,256,511,1024};
    for (unsigned i=0;i<sizeof sizes/sizeof sizes[0];i++) for (unsigned shape=0;shape<5;shape++)
        for (uint32_t seed=1;seed<=4;seed++) for(unsigned path=0;path<2;path++)
            if (!one(sizes[i],shape,seed,path,argc==2)) {
                fprintf(stderr,"sort fixture: size=%u shape=%u seed=%u path=%u\n",sizes[i],shape,seed,path);
                return 1;
            }
    puts("640 ordered whole-record results and callback pointer observations");
    return 0;
}
