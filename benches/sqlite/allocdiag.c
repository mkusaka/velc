#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
void *__real_malloc(size_t);
void *__real_calloc(size_t,size_t);
void *__real_realloc(void*,size_t);
void __real_free(void*);
enum {SLOTS=1048576,CLASSES=4096};
struct rec { uintptr_t addr; unsigned cls; unsigned mode; };
struct count { size_t n; unsigned long long ops[4], alloc[3], live[3], peak[3]; int used; };
static struct rec slots[SLOTS], spare[SLOTS];
static unsigned tombstones;
static struct count classes[CLASSES];
static unsigned long long dropped;
static int reporting;
static unsigned cls(size_t n){
 unsigned idx=(n^(n>>13)^(n>>30))&(CLASSES-1);
 for(unsigned i=0;i<CLASSES;i++,idx=(idx+1)&(CLASSES-1)){
  if(!classes[idx].used){classes[idx].used=1;classes[idx].n=n;return idx;}
  if(classes[idx].n==n)return idx;
 }
 return CLASSES;
}
static unsigned slot(uintptr_t a){
 unsigned at=(unsigned)(((a>>4)*11400714819323198485ull)>>44);
 unsigned first=SLOTS;
 for(unsigned i=0;i<SLOTS;i++,at=(at+1)&(SLOTS-1)){
  if(slots[at].addr==a)return at;
  if(slots[at].addr==1&&first==SLOTS)first=at;
  if(!slots[at].addr)return first==SLOTS?at:first;
 }
 return first;
}
static void compact(void){
 if(tombstones<65536)return;
 memcpy(spare,slots,sizeof slots);
 memset(slots,0,sizeof slots);
 for(unsigned i=0;i<SLOTS;i++)if(spare[i].addr>1){
  unsigned at=slot(spare[i].addr);
  if(at==SLOTS){dropped++;continue;}
  slots[at]=spare[i];
 }
 tombstones=0;
}
static void forget(uintptr_t a){
 if(!a||reporting)return;
#ifdef ONLY_CLASSES
 unsigned which=slot(a);
 if(which==SLOTS||slots[which].addr!=a)return;
#endif
 unsigned idx=slot(a);
 if(idx==SLOTS||slots[idx].addr!=a){dropped++;return;}
 struct rec r=slots[idx];
 if(r.cls>=CLASSES||!classes[r.cls].live[r.mode]){dropped++;return;}
 classes[r.cls].live[r.mode]--;classes[r.cls].ops[3]++;slots[idx].addr=1;tombstones++;compact();
}
static void track(void *p,size_t n,unsigned op){
 if(reporting)return;
 unsigned c=cls(n);
 if(c==CLASSES){dropped++;return;}
 classes[c].ops[op]++;
 if(!p)return;
 uintptr_t a=(uintptr_t)p;
 unsigned m=2;
#ifdef VELC_HEADER
 /* The live block's 24-byte header has mapped_len at +8. A slot stores
    zero in the older format and a non-page-multiple stride in the new one. */
 size_t mapped;
 memcpy(&mapped,(const void *)(a-24+8),sizeof mapped);
 m=mapped!=0 && mapped%4096==0;
#endif
 struct count *r=&classes[c];
 r->alloc[m]++;
#ifdef ONLY_CLASSES
 if(n!=4368 && n!=4104 && n!=4096)return;
#endif
 unsigned idx=slot(a);
 if(idx==SLOTS||slots[idx].addr==a){dropped++;return;}
 if(slots[idx].addr==1)tombstones--;
 slots[idx]=(struct rec){a,c,m};
 if(++r->live[m]>r->peak[m])r->peak[m]=r->live[m];
}
void *__wrap_malloc(size_t n){void *p=__real_malloc(n);track(p,n,0);return p;}
void *__wrap_calloc(size_t n,size_t s){void *p=__real_calloc(n,s);track(p,n&&s>SIZE_MAX/n?SIZE_MAX:n*s,1);return p;}
void *__wrap_realloc(void *p,size_t n){
 uintptr_t old=(uintptr_t)p;
 void *q=__real_realloc(p,n);
 if(q||!n)forget(old);
 track(q,n,2);return q;
}
void __wrap_free(void *p){forget((uintptr_t)p);__real_free(p);}
static void report(void){
 reporting=1;
 fprintf(stderr,"dropped,%llu\n",dropped);
 fputs("bytes,malloc,calloc,realloc,retired,pool,mapped,unknown,peak_pool,peak_mapped,peak_unknown\n",stderr);
 for(unsigned i=0;i<CLASSES;i++)if(classes[i].used){
  struct count *r=&classes[i];
  fprintf(stderr,"%zu,%llu,%llu,%llu,%llu,%llu,%llu,%llu,%llu,%llu,%llu\n",r->n,r->ops[0],r->ops[1],r->ops[2],r->ops[3],r->alloc[0],r->alloc[1],r->alloc[2],r->peak[0],r->peak[1],r->peak[2]);
 }
}
__attribute__((constructor)) static void init(void){if(atexit(report))_Exit(90);}
