/* getaddrinfo, getnameinfo and their cancellation. See resolver.sh. */
#include "gaps.h"
#include <arpa/inet.h>
#include <dirent.h>
#include <net/if.h>
#include <netdb.h>
#include <pthread.h>
#include <resolv.h>

static void info(const char *host, const char *serv, const struct addrinfo *hint)
{
	struct addrinfo *list = (void *)1;
	errno = 0;
	int r = getaddrinfo(host, serv, hint, &list), e = errno;
	printf("gai %s %s", host ? host : "(null)", serv ? serv : "(null)");
	if (hint) printf(" flags %x family %d type %d proto %d", hint->ai_flags, hint->ai_family, hint->ai_socktype, hint->ai_protocol);
	printf(" = %d", r);
	if (r == EAI_SYSTEM) printf(" errno %d", e);
	if (r) { printf(" out %d\n", list == (void *)1); return; }
	printf(" canon [%s]", list->ai_canonname ? list->ai_canonname : "(null)");
	for (struct addrinfo *a = list; a; a = a->ai_next) {
		char t[64] = "?"; unsigned scope = 0, port = 0, flow = 0;
		if (a->ai_family == AF_INET) { struct sockaddr_in *s = (void *)a->ai_addr; inet_ntop(AF_INET, &s->sin_addr, t, 64); port = ntohs(s->sin_port); for (int i = 0; i < 8; i++) flow |= s->sin_zero[i]; }
		else { struct sockaddr_in6 *s = (void *)a->ai_addr; inet_ntop(AF_INET6, &s->sin6_addr, t, 64); port = ntohs(s->sin6_port); scope = s->sin6_scope_id; flow = s->sin6_flowinfo; }
		printf(" {%d %d/%d len %d fam %d %s%%%u:%u z%u f%d%s}", a->ai_family, a->ai_socktype, a->ai_protocol, a->ai_addrlen, a->ai_addr->sa_family, t, scope, port, flow, a->ai_flags, a->ai_canonname == list->ai_canonname ? "" : " other canon");
	}
	printf("\n");
	/* Detached segments may be freed separately. */
	if (list->ai_next) { struct addrinfo *rest = list->ai_next; list->ai_next = 0; freeaddrinfo(rest); }
	freeaddrinfo(list);
}
static void named(int family, const char *text, unsigned scope, int port, int flags, int hostlen, int servlen, int sl)
{
	union { struct sockaddr s; struct sockaddr_in a; struct sockaddr_in6 b; } u;
	char h[400], s[100];
	memset(&u, 0, sizeof u); memset(h, 'h', sizeof h); memset(s, 's', sizeof s); h[399] = s[99] = 0;
	u.s.sa_family = family;
	if (family == AF_INET) { inet_pton(AF_INET, text, &u.a.sin_addr); u.a.sin_port = htons(port); }
	else { inet_pton(AF_INET6, text, &u.b.sin6_addr); u.b.sin6_port = htons(port); u.b.sin6_scope_id = scope; }
	errno = 0;
	int r = getnameinfo(&u.s, sl, hostlen < 0 ? 0 : h, hostlen < 0 ? 0 : hostlen, servlen < 0 ? 0 : s, servlen < 0 ? 0 : servlen, flags);
	h[320] = 0; s[40] = 0;
	printf("gni %s%%%u:%d flags %x %d/%d/%d = %d", text, scope, port, flags, hostlen, servlen, sl, r);
	if (!r || r == EAI_OVERFLOW) printf(" [%s] [%s]", hostlen < 0 ? "" : h, servlen < 0 ? "" : s);
	printf("\n");
}

static void config(void)
{
	static const char *hosts[] = {0, "plain.test", "only4.test", "only6.test", "1.2.3.4", "::1", "hosts1", "none.test", ""};
	for (int flags = 0; flags < 64; flags += 32) for (int f = 0; f < 3; f++) for (int m = 0; m < 3; m++) for (int i = 0; i < 9; i++) {
		struct addrinfo h = {.ai_flags = flags | (int[]){0, AI_V4MAPPED, AI_NUMERICHOST}[m], .ai_family = (int[]){0, AF_INET, AF_INET6}[f], .ai_socktype = SOCK_STREAM};
		info(hosts[i], i ? 0 : "web", &h);
		if (!i) info(0, "80", &h);
	}
}

/* Cancellation. The descriptors in use show whether the call cleaned up. */
static int descriptors(void)
{
	DIR *d = opendir("/proc/self/fd"); int n = 0;
	while (readdir(d)) n++;
	closedir(d);
	return n;
}
static int reached, code; static unsigned char answer[512];
static void look4(void) { struct addrinfo *a; code = getaddrinfo("silent.test", 0, 0, &a); }
static void byname(void) { code = gethostbyname("silent.test") != 0; }
static void query(void) { code = res_query("silent.test", 1, 1, answer, 512); }
static void hosts(void) { struct addrinfo *a; code = getaddrinfo("hosts1", 0, 0, &a); if (!code) freeaddrinfo(a); }
static void literal(void) { struct addrinfo *a; code = getaddrinfo("1.2.3.4", "80", 0, &a); if (!code) freeaddrinfo(a); }
static void probe(void) { struct addrinfo *a, h = {.ai_flags = AI_ADDRCONFIG}; code = getaddrinfo("1.2.3.4", "80", &h, &a); if (!code) freeaddrinfo(a); }
static void reverse(void) { struct sockaddr_in s = {.sin_family = AF_INET, .sin_addr = {htonl(0x0a000001)}}; char b[300]; code = getnameinfo((void *)&s, sizeof s, b, 300, 0, 0, 0); }
static void reversehosts(void) { struct sockaddr_in s = {.sin_family = AF_INET, .sin_addr = {htonl(0x0a00004d)}}; char b[300]; code = getnameinfo((void *)&s, sizeof s, b, 300, 0, 0, 0); }
static void tcp(void) { code = res_query("big.test", 1, 1, answer, 512); }
static void service(void) { struct servent s, *r; char b[64]; code = getservbyname_r("web", "tcp", &s, b, 64, &r); }
static void index_of(void) { code = if_nametoindex("lo"); }
struct job { void (*run)(void); int state; };
static void *body(void *p)
{
	struct job *j = p;
	pthread_setcancelstate(j->state, 0);
	pthread_cancel(pthread_self());
	errno = 0;
	j->run();
	int e = errno;
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0);
	reached = 1; printf("  result %d errno %d\n", code, code < 0 ? e : 0);
	return 0;
}
static void *waiting(void *p) { ((struct job *)p)->run(); reached = 1; return 0; }
static void cancel(void)
{
	static const struct { const char *name; void (*run)(void); int state; } list[] = {
#define P(f) {#f, f, PTHREAD_CANCEL_ENABLE}, {#f " masked", f, PTHREAD_CANCEL_MASKED}
		P(look4), P(byname), P(query), P(tcp), P(hosts), P(literal), P(probe), P(reverse), P(reversehosts), P(service), P(index_of)};
	for (unsigned i = 0; i < sizeof list / sizeof *list; i++) {
		struct job j = {list[i].run, list[i].state}; pthread_t t; void *r; int before = descriptors();
		reached = 0;
		pthread_create(&t, 0, body, &j); pthread_join(t, &r);
		printf("pending %s: canceled %d reached %d leaked %d\n", list[i].name, r == PTHREAD_CANCELED, reached, descriptors() - before);
	}
	/* Cancelled while the server stays silent. */
	void (*slow[])(void) = {look4, byname, query};
	for (int i = 0; i < 3; i++) {
		struct job j = {slow[i], 0}; pthread_t t; void *r; int before = descriptors(); struct timespec a, b;
		reached = 0; clock_gettime(CLOCK_MONOTONIC, &a);
		pthread_create(&t, 0, waiting, &j); usleep(150000); pthread_cancel(t); pthread_join(t, &r); clock_gettime(CLOCK_MONOTONIC, &b);
		printf("waiting %d: canceled %d reached %d leaked %d prompt %d\n", i, r == PTHREAD_CANCELED, reached, descriptors() - before, (b.tv_sec - a.tv_sec) * 1000 + (b.tv_nsec - a.tv_nsec) / 1000000 < 700);
	}
	/* The library still works. */
	info("plain.test", 0, 0);
}

/* Without a network every query runs into its timeout. */
static void down(void)
{
	static const char *hosts[] = {0, "1.2.3.4", "::1", "hosts1", ""};
	for (int flags = 0; flags < 64; flags += 32) for (int f = 0; f < 3; f++) for (int i = 0; i < 5; i++) {
		struct addrinfo h = {.ai_flags = flags, .ai_family = (int[]){0, AF_INET, AF_INET6}[f], .ai_socktype = SOCK_STREAM};
		info(hosts[i], i ? 0 : "80", &h);
	}
	info("plain.test", 0, 0); info("only6.test", "80", &(struct addrinfo){.ai_flags = AI_ADDRCONFIG});
}

int main(int argc, char **argv)
{
	setvbuf(stdout, 0, _IOFBF, 1 << 16);
	if (argc > 1 && !strcmp(argv[1], "down")) { down(); return 0; }
	if (argc > 1 && !strcmp(argv[1], "config")) { config(); return 0; }
	if (argc > 1 && !strcmp(argv[1], "cancel")) { cancel(); return 0; }
	static const char *names[] = {0, "plain", "plain.test", "multi.test", "alias.test", "chain.test", "badchars.test", "none.test", "nodata.test", "only4.test", "only6.test", "mapped.test", "order.test", "many.test", "hosts1", "hosts1alias", "hostsboth", "good", "later", "lasthost", "linkhost", "localhost",
		"1.2.3.4", "1.2", "0x7f.1", "01.02", "256.1.1.1", "::1", "::ffff:1.2.3.4", "fe80::1%lo", "fe80::1%1", "fe80::1%nosuch", "fe80::1%", "2001:db8::1%5", "", "a b", ".", "-dash.test", "servfail.test", "refused.test"};
	for (int f = 0; f < 3; f++) for (unsigned i = 0; i < sizeof names / sizeof *names; i++) {
		struct addrinfo h = {.ai_flags = (i & 1) ? AI_CANONNAME : 0, .ai_family = (int[]){0, AF_INET, AF_INET6}[f], .ai_socktype = SOCK_DGRAM};
		info(names[i], i ? 0 : "7", &h);
	}
	static const int zeros[] = {200, 243, 244, 245, 246, 247, 248, 249, 250, 300, 480};
	for (int i = 0; i < 11; i++) { char n[20]; sprintf(n, "zeros%d", zeros[i]); struct addrinfo h = {.ai_socktype = SOCK_DGRAM}; info(n, 0, &h); }
	info(0, 0, 0); info("plain.test", "web", 0); info("1.2.3.4", 0, 0); info(0, "80", 0);
	static const char *serv[] = {"80", "0", "65535", "65536", "99999999999999999999999", "+80", " 80", "\v80", "-1", "-0", "80 ", "0x50", "", "web", "http", "www", "only", "alone", "alone#x", "odd", "neg", "big", "plus", "lead", "noport", "sctp", "aservicenamethatis31characters1", "aservicenamethatis32characters12", "dup", "long", "tail", "last", "nosuch", "#", "80/tcp", " ", "we"};
	for (unsigned i = 0; i < sizeof serv / sizeof *serv; i++) {
		static const int kinds[][2] = {{0, 0}, {SOCK_STREAM, 0}, {SOCK_DGRAM, 0}, {0, 6}, {0, 17}, {0, 132}, {SOCK_STREAM, 17}, {SOCK_DGRAM, 6}, {SOCK_RAW, 0}};
		for (unsigned k = 0; k < sizeof kinds / sizeof *kinds; k++) { struct addrinfo h = {.ai_socktype = kinds[k][0], .ai_protocol = kinds[k][1], .ai_family = AF_INET, .ai_flags = k == 1 && i % 2 ? AI_NUMERICSERV : 0}; info("1.2.3.4", serv[i], &h); }
	}
	for (int k = 0; k < 6; k++) { struct addrinfo h = {.ai_socktype = (int[]){SOCK_RAW, SOCK_RAW, 9, SOCK_SEQPACKET, -1, 0}[k], .ai_protocol = k == 1 ? 1 : k == 5 ? 99 : 0}; info("1.2.3.4", 0, &h); info(0, 0, &h); }
	for (int bit = 0; bit < 20; bit++) { struct addrinfo h = {.ai_flags = 1 << bit}; info("1.2.3.4", 0, &h); info(0, "80", &h); h.ai_family = AF_INET6; info("only4.test", "80", &h); h.ai_flags |= AI_V4MAPPED | AI_ALL; info("plain.test", "80", &h); }
	for (int f = -1; f < 14; f++) { struct addrinfo h = {.ai_family = f, .ai_flags = f == 5 ? 1 << 20 : 0}; info("1.2.3.4", 0, &h); }
	/* A bad service is reported before a bad name. */
	{ struct addrinfo h = {.ai_flags = AI_NUMERICHOST}; info("nosuchname", "nosuch", &h); info("nosuchname", "80", &h); }
	config();

	static const char *v4[] = {"10.0.0.1", "10.0.0.2", "10.99.0.105", "10.0.0.77", "127.0.0.1", "10.7.9.9", "10.7.9.10", "10.7.9.11", "10.7.9.12", "10.7.0.1", "9.9.9.9"};
	static const char *v6[] = {"2001:db8::1", "::1", "::ffff:10.0.0.1", "::ffff:10.7.0.1", "fe80::9", "fe80::a", "ff02::5", "ff12::5", "febf::1", "fec0::1", "2001:db8:7::6"};
	static const int flags[] = {0, NI_NUMERICHOST, NI_NAMEREQD, NI_NUMERICHOST | NI_NAMEREQD, NI_NOFQDN, NI_NUMERICHOST | NI_NUMERICSCOPE, NI_NUMERICSCOPE};
	for (unsigned k = 0; k < sizeof flags / sizeof *flags; k++) {
		for (unsigned i = 0; i < sizeof v4 / sizeof *v4; i++) named(AF_INET, v4[i], 0, 80, flags[k], 400, 100, 16);
		for (unsigned i = 0; i < sizeof v6 / sizeof *v6; i++) for (unsigned scope = 0; scope < 100; scope += scope ? 98 : 1) named(AF_INET6, v6[i], scope, 80, flags[k], 400, 100, 28);
	}
	for (int p = 78; p < 94; p++) for (int k = 0; k < 3; k++) named(AF_INET, "1.2.3.4", 0, p, (int[]){0, NI_DGRAM, NI_NUMERICSERV}[k] | NI_NUMERICHOST, 30, 40, 16);
	for (int n = -1; n < 9; n++) { named(AF_INET, "1.2.3.4", 0, 80, NI_NUMERICHOST, n, 40, 16); named(AF_INET, "1.2.3.4", 0, 80, NI_NUMERICHOST, 40, n, 16); named(AF_INET, "1.2.3.4", 0, 65535, NI_NUMERICHOST | NI_NUMERICSERV, 40, n, 16); named(AF_INET, "10.0.0.1", 0, 1, 0, n, -1, 16); }
	for (int sl = 0; sl < 32; sl += 4) { named(AF_INET, "1.2.3.4", 0, 80, 3, 40, 40, sl); named(AF_INET6, "::1", 0, 80, 3, 40, 40, sl); named(AF_UNIX, "::1", 0, 80, 3, 40, 40, sl); }

	/* Reentrant host functions with every buffer size. */
	static const char *q[] = {"alias.test", "hostsboth", "1.2.3.4", "none.test"};
	for (int i = 0; i < 4; i++) for (int f = 0; f < 4; f++) for (int off = 0; off < 2; off++) {
		int family = (int[]){AF_INET, AF_INET6, AF_UNSPEC, 77}[f], least = -1; char b[1200]; struct hostent h, *r;
		for (int n = 0; n < 1100; n += n < 60 || i == 2 ? 1 : 7) {
			int e = 99; h.h_length = 0; r = (void *)1; memset(b, 0x55, sizeof b);
			int s = gethostbyname2_r(q[i], family, &h, b + off, n, &r, &e);
			if (s == ERANGE) { if (r || e != 99 || b[off] != 0x55) printf("short result %d %d\n", !!r, e); continue; }
			least = n;
			printf("ghbn2_r %s %d +%d need %d = %d err %d", q[i], family, off, n, s, e);
			if (r) { printf(" %s type %d len %d", r->h_name, r->h_addrtype, r->h_length); for (char **p = r->h_aliases; *p; p++) printf(" a[%s]@%d", *p, (int)(*p - b)); for (char **p = r->h_addr_list; *p; p++) printf(" @%d:%02x", (int)(*p - b), (unsigned char)**p); }
			printf("\n");
			break;
		}
	}
	for (int off = 0; off < 3; off++) for (int f = 0; f < 2; f++) for (int n = 0; n < 200; n++) {
		unsigned char a[16] = {10, 0, 0, 1}; char b[300]; struct hostent h, *r = (void *)1; int e = 99, len = f ? 16 : 4;
		if (f) { memset(a, 0, 16); a[15] = 1; }
		int s = gethostbyaddr_r(a, len, f ? AF_INET6 : AF_INET, &h, b + off, n, &r, &e);
		if (s == ERANGE) continue;
		printf("ghba_r %d +%d need %d = %d err %d %s name@%d\n", f, off, n, s, e, r ? r->h_name : "(null)", r ? (int)(r->h_name - b) : 0);
		break;
	}
	/* The same for services: every byte of the buffer, and where the list points. */
	static const char *sn[] = {"web", "http", "only", "alone", "last", "long", "nosuch", "80", "", "aservicenamethatis31characters1"}, *sp[] = {0, "tcp", "udp", "sctp", ""};
	for (int k = 0; k < 10; k++) for (int j = 0; j < 5; j++) for (int off = 0; off < 9; off += off == 1 ? 6 : 1) for (int n = 0; n < 40; n++) for (int by = 0; by < 2; by++) {
		_Alignas(8) char b[64]; struct servent v = {(void *)1, (void *)1, -5, (void *)1}, *r = (void *)1; unsigned sum = 0;
		int port = htons(78 + k * 2 + n % 2), s; memset(b, 0x55, sizeof b);
		s = by ? getservbyport_r(port, sp[j], &v, b + off, n, &r) : getservbyname_r(sn[k], sp[j], &v, b + off, n, &r);
		int list = (void *)v.s_aliases == (void *)1 ? -1 : (char *)v.s_aliases - b;
		if (list >= 0) { printf("%d %d ", v.s_aliases[0] == v.s_name, !v.s_aliases[1]); memset(b + list, 0, 8); }
		for (int i = 0; i < 64; i++) sum = sum * 31 + (unsigned char)b[i];
		printf("serv%d_r %d %d +%d %d = %d r %d list %d name %d port %d proto %s sum %x\n", by, k, j, off, n, s, r == &v, list,
			by && list >= 0 ? (int)(v.s_name - b) : v.s_name == sn[k], ntohs(v.s_port), v.s_proto == (void *)1 ? "-" : v.s_proto ? v.s_proto : "0", sum);
	}
	return 0;
}
