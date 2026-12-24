#include <resolv.h>
#include <stddef.h>
struct __res_state *(*r)(void) = __res_state;
int (*init)(void) = res_init;
struct __res_state *macro_address(void) { return &_res; }
unsigned long layout[] = {
    sizeof(struct __res_state), __alignof__(struct __res_state),
    offsetof(struct __res_state,retrans), offsetof(struct __res_state,retry),
    offsetof(struct __res_state,options), offsetof(struct __res_state,nscount),
    offsetof(struct __res_state,nsaddr_list), offsetof(struct __res_state,nsaddr),
    offsetof(struct __res_state,id), offsetof(struct __res_state,dnsrch),
    offsetof(struct __res_state,defdname), offsetof(struct __res_state,pfcode),
    offsetof(struct __res_state,sort_list), offsetof(struct __res_state,qhook),
    offsetof(struct __res_state,rhook), offsetof(struct __res_state,res_h_errno),
    offsetof(struct __res_state,_vcsock), offsetof(struct __res_state,_flags),
    offsetof(struct __res_state,_u), offsetof(struct __res_state,_u._ext.nscount),
    offsetof(struct __res_state,_u._ext.nsmap), offsetof(struct __res_state,_u._ext.nssocks),
    offsetof(struct __res_state,_u._ext.nscount6), offsetof(struct __res_state,_u._ext.nsinit),
    offsetof(struct __res_state,_u._ext.nsaddrs), offsetof(struct __res_state,_u._ext._initstamp),
    MAXNS, MAXDFLSRCH, MAXDNSRCH, MAXRESOLVSORT, RES_USE_EDNS0, RES_DEFAULT, __RES
};
void bitfield(struct __res_state *s) {
    s->ndots=9; s->nsort=5; s->ipv6_unavail=1; s->unused=0x496001;
}
