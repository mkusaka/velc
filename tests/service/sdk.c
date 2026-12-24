#include <netdb.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(struct servent),__alignof__(struct servent),
offsetof(struct servent,s_name),offsetof(struct servent,s_aliases),
offsetof(struct servent,s_port),offsetof(struct servent,s_proto)};
struct servent *(*a)(const char *,const char *)=getservbyname;
struct servent *(*b)(int,const char *)=getservbyport;
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
int (*c)(const char *,const char *,struct servent *,char *,size_t,struct servent **)=getservbyname_r;
int (*d)(int,const char *,struct servent *,char *,size_t,struct servent **)=getservbyport_r;
#else
static const int getservbyname_r=0,getservbyport_r=0;
const int *p[]={&getservbyname_r,&getservbyport_r};
#endif
