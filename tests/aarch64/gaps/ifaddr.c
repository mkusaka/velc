/* Runs in a network namespace that the runner has configured. */
#include "gaps.h"
#include <arpa/inet.h>
#include <ifaddrs.h>
#include <net/if.h>
#include <netpacket/packet.h>
static void addr(const char *l, struct sockaddr *s)
{
	char t[64] = "?"; if (!s) { printf(" %s -", l); return; }
	if (s->sa_family == AF_INET) inet_ntop(AF_INET, &((struct sockaddr_in *)s)->sin_addr, t, 64);
	else if (s->sa_family == AF_INET6) { struct sockaddr_in6 *x = (void *)s; inet_ntop(AF_INET6, &x->sin6_addr, t, 50); sprintf(t + strlen(t), "%%%u", x->sin6_scope_id); }
	else if (s->sa_family == AF_PACKET) { struct sockaddr_ll *p = (void *)s; snprintf(t, 64, "if%d type%d len%d proto%d pkt%d", p->sll_ifindex, p->sll_hatype, p->sll_halen, p->sll_protocol, p->sll_pkttype); for (int i = 0; i < p->sll_halen; i++) sprintf(t + strlen(t), ":%02x", p->sll_addr[i]); }
	printf(" %s %d %s", l, s->sa_family, t);
}
int main(void)
{
	struct ifaddrs *a = (void *)1, *i; R("getifaddrs", getifaddrs(&a)); for (i = a; i; i = i->ifa_next) { printf("%s flags %x", i->ifa_name ? i->ifa_name : "(null)", i->ifa_flags); addr("addr", i->ifa_addr); addr("mask", i->ifa_netmask); addr("other", i->ifa_ifu.ifu_dstaddr); printf(" data %d\n", !!i->ifa_data); }
	freeifaddrs(a); freeifaddrs(0);
	struct if_nameindex *n = if_nameindex(); printf("nameindex %d\n", !!n); for (int k = 0; n && (n[k].if_index || n[k].if_name); k++) printf("%u %s\n", n[k].if_index, n[k].if_name); if_freenameindex(n);
	char name[IF_NAMESIZE]; for (int k = 0; k < 40; k++) { memset(name, 'q', sizeof name); errno = 0; char *p = if_indextoname(k, name); int e = errno; printf("index %d %s errno %d\n", k, p ? p : "(null)", e); if (p) R("back", if_nametoindex(p)); }
	R("no name", if_nametoindex("nosuch")); R("empty", if_nametoindex("")); R("long", if_nametoindex("averyveryverylongname")); R("alias", if_nametoindex("fifteencharsxxx")); S("neg", if_indextoname(-1, name));
	while (dup(0) >= 0) ; R("no fds", getifaddrs(&a)); R("no fds index", if_nameindex() == 0); R("no fds name", if_nametoindex("lo")); S("no fds idx", if_indextoname(1, name));
}
