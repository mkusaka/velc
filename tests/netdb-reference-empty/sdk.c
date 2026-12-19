#include <netdb.h>
#include <stddef.h>
#define FIELD(T,f) offsetof(struct T,f)
const unsigned long record[]={sizeof(struct hostent),FIELD(hostent,h_name),FIELD(hostent,h_aliases),FIELD(hostent,h_addrtype),FIELD(hostent,h_length),FIELD(hostent,h_addr_list),sizeof(struct netent),FIELD(netent,n_name),FIELD(netent,n_aliases),FIELD(netent,n_addrtype),FIELD(netent,n_net)};
char **alias(struct hostent *p) {return &p->h_addr;}
