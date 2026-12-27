/* The files of the resolver and the answers of a name server.
 * what, answer flags, /etc/hosts, 1, more of /etc/resolv.conf, 1, answer behind the question */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <fcntl.h>
#include <net/if.h>
#include <netdb.h>
#include <poll.h>
#include <resolv.h>
#include <sched.h>
#include <signal.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <unistd.h>
#include "fuzz.h"

const char *const fuzz_words[] = {"127.0.0.1 host.test\n", "::1 host.test alias\n", "1.2.3.4 other host.test\n", "fe80::1%lo host.test\n", "#", "\n", "\t", " ", "search a.test b.test\n", "domain c.test\n", "options ndots:2\n", "options ndots:99\n",
	"nameserver ::1\n", "nameserver bad\n", "\xc0\x0c\0\1\0\1\0\0\0\1\0\4", "\xc0\x0c", "\0", 0};
const size_t fuzz_max = 500;
struct answer { unsigned char bytes[600]; unsigned size, flags, id; };
static struct answer *answer;
static int hosts, conf;

/* Whether the name at p of n bytes leads to the identifier of the answer, on the way of dn_expand. */
static int name_has_id(const unsigned char *a, size_t n, size_t p)
{
	size_t room = 254;
	for (size_t i = 0; i < n && p < n; i += 2) {
		size_t length = a[p];
		if (length & 0xc0) {
			if (p + 1 == n) return 0;
			if ((p = (length & 0x3f) << 8 | a[p + 1]) < 2) return 1;
		} else {
			if (room != 254) room--;
			if (!length || length >= n - p - 1 || length >= room) return 0;
			room -= length, p += 1 + length;
		}
	}
	return 0;
}
/* Whether a name that the library takes from the answer has bytes of the identifier: any alias, or the last
 * name of an address. The way is that of __dns_parse. */
static int answer_has_id(const unsigned char *a, size_t n, size_t p)
{
	int id = 0;
	if (a[3] & 15) return 0;
	for (unsigned count = a[7]; count--;) {
		while (p < n && a[p] - 1u < 127) p++;
		if (p + 12 > n) break;
		p += 1 + !!a[p];
		size_t length = a[p + 8] * 256u + a[p + 9];
		if (length + 10 > n - p) break;
		if (a[p + 1] == 12) id = name_has_id(a, n, p + 10);
		if (a[p + 1] == 5) id |= name_has_id(a, n, p + 10);
		p += 10 + length;
	}
	return id;
}
static size_t reply(const unsigned char *q, size_t n, unsigned char *a)
{
	size_t size = answer->size;
	/* Only an identifier, a code and the question that fit: any other answer is a second of waiting. */
	memcpy(a, q, n), memcpy(a + n, answer->bytes, size);
	a[2] = 0x81 | (answer->flags & 0x60 ? 0 : 2), a[3] = answer->flags & 1 ? 0x83 : 0x80, a[7] = answer->flags >> 1 & 7;
	/* getnameinfo has room for 512 bytes. */
	int address = q[n - 3] == 12;
	answer->id |= answer_has_id(a, address && n + size > 512 ? 512 : n + size, n);
	return n + size;
}
static void serve(int u, int t)
{
	unsigned char q[600], a[1300];
	prctl(PR_SET_PDEATHSIG, SIGKILL);
	for (;;) {
		struct pollfd p[2] = {{u, POLLIN, 0}, {t, POLLIN, 0}};
		poll(p, 2, -1);
		struct sockaddr_in from;
		socklen_t length = sizeof from;
		if (p[0].revents) {
			ssize_t n = recvfrom(u, q, sizeof q, 0, (void *)&from, &length);
			if (n > 16) sendto(u, a, reply(q, n, a), 0, (void *)&from, length);
		}
		if (p[1].revents) {
			int c = accept(t, 0, 0);
			size_t got = 0;
			for (ssize_t r; got < 2 || got < q[0] * 256u + q[1] + 2; got += r) if ((r = read(c, q + got, sizeof q - got)) <= 0) break;
			if (got > 18) {
				size_t n = reply(q + 2, got - 2, a + 2);
				a[0] = n >> 8, a[1] = n, a[4] &= ~2;
				if (write(c, a, n + 2) < 0) {}
			}
			close(c);
		}
	}
}
void fuzz_setup(void)
{
	struct ifreq r = {.ifr_name = "lo"};
	struct sockaddr_in local = {.sin_family = AF_INET, .sin_port = htons(53), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	/* run.py starts this target in a namespace of users; files and network are private to the worker. */
	if (unshare(CLONE_NEWNS | CLONE_NEWNET) || mount("none", "/", 0, MS_REC | MS_PRIVATE, 0) || mount("etc", "/etc", "tmpfs", 0, 0)) abort();
	int s = socket(AF_INET, SOCK_DGRAM, 0), t = socket(AF_INET, SOCK_STREAM, 0);
	if (ioctl(s, SIOCGIFFLAGS, &r)) abort();
	r.ifr_flags |= IFF_UP;
	if (ioctl(s, SIOCSIFFLAGS, &r)) abort();
	setsockopt(t, SOL_SOCKET, SO_REUSEADDR, &(int){1}, sizeof(int));
	if (bind(s, (void *)&local, sizeof local) || bind(t, (void *)&local, sizeof local) || listen(t, 16)) abort();
	hosts = open("/etc/hosts", O_RDWR | O_CREAT, 0644), conf = open("/etc/resolv.conf", O_RDWR | O_CREAT, 0644);
	answer = mmap(0, sizeof *answer, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	if (hosts < 0 || conf < 0 || answer == MAP_FAILED) abort();
	if (!fork()) serve(s, t);
	close(s), close(t);
}
static size_t upto(const unsigned char **from)
{
	const unsigned char *b = rest(), *end = memchr(b, 1, left());
	size_t n = end ? (size_t)(end - b) : left();
	*from = part(n);
	if (left()) byte();
	return n;
}
static void fill(int f, const void *bytes, size_t n, const char *last)
{
	if (ftruncate(f, 0) || pwrite(f, bytes, n, 0) != (ssize_t)n || pwrite(f, last, strlen(last), n) < 0) abort();
}
static void show(const struct hostent *h)
{
	put_int("found", !!h);
	if (!h) { put_int("h_errno", h_errno); return; }
	put_text("name", h->h_name), put_int("family", h->h_addrtype);
	for (char **p = h->h_aliases; *p; p++) put_text("alias", *p);
	for (char **p = h->h_addr_list; *p; p++) put("address", *p, h->h_length);
}
static int put_info(const char *name, const struct addrinfo *want, struct addrinfo **list)
{
	int r = getaddrinfo(name, "80", want, list);
	put_int("getaddrinfo", r);
	if (r) return r;
	put_text("canonical", (*list)->ai_canonname);
	for (struct addrinfo *p = *list; p; p = p->ai_next) put_int("family", p->ai_family), put("address", p->ai_addr, p->ai_addrlen);
	return 0;
}
void fuzz_one(void)
{
	unsigned what = byte(), flags = byte();
	const unsigned char *h, *c;
	size_t hn = upto(&h), cn = upto(&c);
	if (undefined("resolver-wait", memmem(c, cn, "nameserver", 10) || memmem(c, cn, "timeout", 7) || memmem(c, cn, "attempts", 8))) return;
	/* The server always answers. A short timeout would make a busy machine look like a difference: without
	 * an answer the name of an address is its number. */
	fill(hosts, h, hn, ""), fill(conf, c, cn, "\nnameserver 127.0.0.1\noptions timeout:5 attempts:1\n");
	answer->size = left() < sizeof answer->bytes ? left() : sizeof answer->bytes, answer->flags = flags, answer->id = 0;
	memcpy(answer->bytes, rest(), answer->size);
	const char *name = what & 16 ? "host.test" : "alias";
	int family = what & 8 ? AF_INET6 : what & 4 ? AF_UNSPEC : AF_INET;
	switch (what & 3) {
	case 0: case 1: {
		struct addrinfo want = {.ai_family = family, .ai_socktype = SOCK_STREAM, .ai_flags = AI_CANONNAME | (what & 32 ? AI_V4MAPPED | AI_ALL : 0)}, *list = 0;
		if (!put_info(name, &want, &list)) freeaddrinfo(list);
		break; }
	case 2: h_errno = 55, show(gethostbyname2(name, family == AF_INET6 ? AF_INET6 : AF_INET)); break;
	case 3: {
		unsigned char address[16] = {what & 16 ? 127 : 1, what & 16 ? 0 : 2, what & 16 ? 0 : 3, what & 16 ? 1 : 4};
		if (family == AF_INET6) memset(address, 0, 16), address[15] = 1;
		h_errno = 55, show(gethostbyaddr(address, family == AF_INET6 ? 16 : 4, family == AF_INET6 ? AF_INET6 : AF_INET));
		break; }
	}
	/* Only the server sees the answer. */
	uncompared("resolver-id", answer->id);
}
