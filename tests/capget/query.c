#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern int capget(void *, void *);
struct header { uint32_t version; int32_t pid; };
struct data { uint32_t effective, permitted, inheritable; };
_Static_assert(sizeof(struct header)==8 && sizeof(struct data)==12,"Linux x86-64 records");
static const uint32_t native=0x20080522u;
static const uint32_t guard=0xcafe4567u;
int main(void)
{
    struct { uint32_t a; struct header h; uint32_t b; } version={guard,{0,0},guard};
    struct { uint32_t a; struct data d[2]; uint32_t b; } snapshot, pristine;
    memset(&snapshot,0xa7,sizeof snapshot);
    memcpy(&pristine,&snapshot,sizeof snapshot);
    errno=EINTR;
    if(capget(&version.h,0)!=0 || errno!=EINTR || version.h.version!=native ||
       version.h.pid!=0 || version.a!=guard || version.b!=guard) return 1;
    version.h.version=1;
    errno=EINTR;
    if(capget(&version.h,snapshot.d)!=-1 || errno!=EINVAL || version.h.version!=native ||
       version.h.pid!=0 || version.a!=guard || version.b!=guard ||
       memcmp(&snapshot,&pristine,sizeof snapshot)) return 2;
    errno=EINTR;
    if(capget(&version.h,snapshot.d)!=0 || errno!=EINTR || version.h.version!=native ||
       version.h.pid!=0 || version.a!=guard || version.b!=guard ||
       snapshot.a!=pristine.a || snapshot.b!=pristine.b) return 3;
    for(unsigned i=0;i<2;i++)
        if(snapshot.d[i].effective & ~snapshot.d[i].permitted) return 4;
    puts("PASS capget self-only negotiation, errno and canaries");
    return 0;
}
