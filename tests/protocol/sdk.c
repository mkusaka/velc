#include <netdb.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(struct protoent),__alignof__(struct protoent),
offsetof(struct protoent,p_name),offsetof(struct protoent,p_aliases),offsetof(struct protoent,p_proto)};
struct protoent *(*a)(void)=getprotoent;
struct protoent *(*b)(const char*)=getprotobyname;
struct protoent *(*c)(int)=getprotobynumber;
void (*d)(int)=setprotoent;
void (*e)(void)=endprotoent;
