/* Runs in private network and mount namespaces with a loopback DNS server. */
#include "gaps.h"
#include <arpa/inet.h>
#include <arpa/nameser.h>
#include <netdb.h>
#include <netinet/in.h>
#include <resolv.h>

struct address { int family; unsigned scope; unsigned char addr[16]; int key; };
/* The private lookup entry points have the same interface on both sides. */
extern int __lookup_name(struct address *, char *, const char *, int, int) __attribute__((weak, visibility("hidden")));
extern int __velc_lookup_name(struct address *, char *, const char *, int, int) __attribute__((weak, visibility("hidden")));

static void host(const char *label, struct hostent *h, int e)
{
	printf("%s: h_errno %d errno %d", label, h_errno, e);
	if (!h) { printf(" null\n"); return; }
	printf(" [%s] type %d len %d", h->h_name, h->h_addrtype, h->h_length);
	for (char **p = h->h_aliases; *p; p++) printf(" alias [%s]", *p);
	for (char **p = h->h_addr_list; *p; p++) { char t[64]; printf(" %s", inet_ntop(h->h_addrtype, *p, t, 64)); }
	printf("\n");
}
static void fwd(const char *name, int family) { h_errno = 55; errno = 0; struct hostent *h = family ? gethostbyname2(name, family) : gethostbyname(name); int e = h ? 0 : errno; char l[300]; snprintf(l, 300, "%s/%d", name, family); host(l, h, e); }
static void rev(const char *text, int family, int len) { unsigned char a[16] = {0}; inet_pton(family, text, a); h_errno = 55; errno = 0; struct hostent *h = gethostbyaddr(a, len, family); int e = h ? 0 : errno; host(text, h, e); }
static void look(const char *name, int family, int flags)
{
	struct address a[48]; char canon[256] = ""; errno = 0;
	int n = (__lookup_name ? __lookup_name : __velc_lookup_name)(a, canon, name, family, flags);
	printf("lookup %s family %d flags %x = %d", name ? name : "(null)", family, flags, n);
	if (n > 0) printf(" canon [%s]", canon);
	for (int i = 0; i < n; i++) { char t[64]; printf(" %s%%%u", inet_ntop(a[i].family, a[i].addr, t, 64), a[i].scope); }
	printf("\n");
}
static void query(const char *name, int type, int size)
{
	unsigned char b[70000]; memset(b, 0xee, sizeof b); h_errno = 55; errno = 0; int r = res_query(name, 1, type, b, size), e = errno; unsigned long h = 5381;
	/* The identifier is random; the rest is not. */
	int shown = r < size ? r : size; for (int i = 2; i < shown; i++) h = h * 33 + b[i];
	printf("res_query %s %d size %d = %d h_errno %d errno %d hash %lx untouched %d\n", name, type, size, r, h_errno, e, r > 0 ? h : 0, r < 0 ? 0 : b[size] == 0xee);
}

int main(int argc, char **argv)
{
	static const char *names[] = {"plain", "plain.test", "plain.test.", "multi.test", "alias.test", "chain.test", "none.test", "nodata.test", "badchars.test", "only6.test", "only4.test", "big.test", "many.test", "garbage.test", "wrongid.test",
		"hosts1", "hosts2", "HOSTS1", "hosts1alias", "hosts6", "hostsboth", "comment", "twice", "1.2.3.4", "1.2", "0x7f.1", "1.2.3.4.5", "256.1.1.1", "::1", "fe80::1%lo", "fe80::1%1", "fe80::1%nosuch", "::ffff:1.2.3.4", "1:2:3:4:5:6:7:8", "", ".", "..", "a..b", "a.b..", "-dash.test", "under_score.test", "under_score.hosts", "sub.dom.test", "searchonly", "abs.other", "localhost", "a b", 0};
	if (argc > 1 && !strcmp(argv[1], "slow")) {
		/* Every one of these waits for its timeout. */
		static const char *bad[] = {"silent.test", "lost.test", "servfail.test", "refused.test", "formerr.test", "short.test", 0};
		for (int i = 0; bad[i]; i++) { query(bad[i], 1, 512); fwd(bad[i], 0); }
		return 0;
	}
	for (int i = 0; names[i]; i++) { fwd(names[i], 0); fwd(names[i], AF_INET6); }
	fwd("plain.test", 77); char l[300]; memset(l, 'a', 299);
	for (int n = 60; n < 68; n++) { memset(l, 'a', 299); strcpy(l + n, ".test"); fwd(l, 0); } for (int i = 0; i < 299; i++) l[i] = i % 50 == 49 ? '.' : 'a'; l[299] = 0; fwd(l, 0); l[255] = 0; fwd(l, 0); l[254] = 0; fwd(l, 0); l[253] = 0; fwd(l, 0); l[200] = 0; fwd(l, 0);
	rev("10.0.0.1", AF_INET, 4); rev("10.0.0.2", AF_INET, 4); rev("10.99.0.105", AF_INET, 4); rev("127.0.0.1", AF_INET, 4); rev("2001:db8::1", AF_INET6, 16); rev("2001:db8::9", AF_INET6, 16); rev("::ffff:10.0.0.1", AF_INET6, 16); rev("::1", AF_INET6, 16); rev("10.0.0.1", AF_INET, 16); rev("10.0.0.1", AF_INET6, 4); rev("10.0.0.1", 9, 4); rev("10.0.0.77", AF_INET, 4);
	for (int fam = 0; fam < 3; fam++) for (int f = 0; f < 5; f++) { static const int flags[] = {0, 1, 8, 24, 4}, fams[] = {0, AF_INET, AF_INET6}; static const char *q[] = {0, "multi.test", "only4.test", "only6.test", "hostsboth", "hosts1", "1.2.3.4", "::1", "none.test", "nodata.test", "order.test", "alias.test", "mapped.test"}; for (int i = 0; i < 13; i++) look(q[i], fams[fam], flags[f]); }
	static const char *rq[] = {"plain.test", "plain", "none.test", "nodata.test", "big.test", "garbage.test", "a..b", "", 0};
	for (int i = 0; rq[i]; i++) { query(rq[i], 1, 512); query(rq[i], 1, 20); query(rq[i], 16, 600); query(rq[i], 1, 4000); query(rq[i], 1, 65000); query(rq[i], 28, 100); }
	unsigned char b[600]; h_errno = 55; R("res_querydomain", res_querydomain("plain", "test", 1, 1, b, 512)); R("res_querydomain none", res_querydomain("none", "test", 1, 1, b, 512)); memset(l, 'a', 299); l[250] = 0; R("res_querydomain long", res_querydomain(l, "test", 1, 1, b, 512)); for (int i = 0; i < 299; i++) l[i] = i % 50 == 49 ? '.' : 'a'; l[248] = 0; R("res_querydomain 253", res_querydomain(l, "test", 1, 1, b, 512)); l[249] = 0; l[248] = 'b'; R("res_querydomain 254", res_querydomain(l, "test", 1, 1, b, 512));
	R("res_search", res_search("plain.test", 1, 1, b, 512)); unsigned char q[300]; int n = res_mkquery(0, "plain.test", 1, 1, 0, 0, 0, q, 300); R("res_send", res_send(q, n, b, 512)); printf("id kept %d\n", q[0] == b[0] && q[1] == b[1]); R("res_send small", res_send(q, n, b, 12)); R("res_send zero", res_send(q, n, b, 0)); R("res_send short query", res_send(q, 1, b, 512));
	int fd = dup(0); printf("fd %d\n", fd); close(fd); while (dup(0) >= 0) ; fwd("plain.test", 0); R("no fds", res_query("plain.test", 1, 1, b, 512));
}
