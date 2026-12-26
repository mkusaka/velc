/* The resolver on malformed answers. The name server is a child of this
 * program on the loopback device; it derives an answer from the number in the
 * name of the question, so it is the same for both libraries.
 * usage: answers CASES */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <arpa/nameser.h>
#include <errno.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <resolv.h>
#include <setjmp.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <unistd.h>

enum { PAGE = 65536 };
static uint64_t seed;
static sigjmp_buf back;
static void fault(int n) { siglongjmp(back, n); }
static unsigned rnd(unsigned n) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; return (seed >> 11) % n; }

/* An answer to question q of n bytes. TCP answers have a prefix of two bytes. */
static size_t reply(const unsigned char *q, size_t n, unsigned char *a, int tcp)
{
	size_t at = 12, records;
	unsigned long number = 0;
	unsigned kind;
	/* The number: decimal digits of the first label, or the first four labels of an address. */
	for (size_t i = 13; i < n && q[i] >= '0' && q[i] <= '9'; i++) number = number * 10 + q[i] - '0';
	for (size_t i = 12; i + 4 < n && q[i]; i += q[i] + 1) if (q[i] == 1 || q[i] == 2 || q[i] == 3)
		if (memchr(q + 12, 'p', n - 16)) number = number * 31 + strtoul((char[]){q[i + 1], q[i] > 1 ? q[i + 2] : 0, q[i] > 2 ? q[i + 3] : 0, 0}, 0, 16);
	kind = n > 3 ? q[n - 3] : 0;
	seed = 88172645463325252u + number * 2654435761u + kind + 1000 * tcp; for (int i = 0; i < 4; i++) rnd(2);
	memset(a, 0, 12);
	if (!rnd(6)) a[rnd(4) ? 5 : 4] = rnd(256); else { memcpy(a + 12, q + 12, n - 12); at = n; a[5] = 1; }
	a[7] = records = rnd(6);
	while (records--) {
		size_t length;
		if (rnd(3)) { a[at++] = 0xc0; a[at++] = 12; }
		else if (rnd(2)) a[at++] = 0;
		else { a[at++] = 1 + rnd(3); a[at] = 'a' + rnd(26); a[at + 1] = rnd(256); a[at + 2] = 'x'; at += a[at - 1]; a[at++] = 0; }
		int type = rnd(4) ? kind : rnd(2) ? 5 : rnd(256);
		a[at++] = rnd(9) ? 0 : 1; a[at++] = type; a[at++] = 0; a[at++] = 1;
		for (int i = 0; i < 4; i++) a[at++] = rnd(256);
		length = type == 1 ? 4 : type == 28 ? 16 : 1 + rnd(12);
		if (!rnd(12)) length = rnd(20);
		a[at++] = 0; a[at++] = length;
		if (type == 5 || type == 12) {
			size_t from = at, end = at + length;
			while (at + 3 < end) { a[at++] = 1; a[at++] = 'a' + rnd(26); }
			if (rnd(3)) { a[at++] = 0; } else { unsigned to = rnd(3) ? rnd(at + 4) : 12; a[at++] = 0xc0 | to >> 8; a[at++] = to; }
			a[from - 1] = at - from;
		} else while (length--) a[at++] = rnd(256);
	}
	for (int i = rnd(4); i--; ) switch (rnd(3)) {
	case 0: a[4 + rnd(at - 4)] = rnd(256); break;
	case 1: at -= rnd(at / 2); if (at < 4) at = 4; break;
	case 2: if (!rnd(4)) while (at < 600 + rnd(100)) a[at++] = rnd(3); break;
	}
	a[0] = q[0]; a[1] = q[1]; a[2] = 0x81; a[3] = rnd(8) ? 0xb0 : 0xb3;
	/* Every sixteenth question is answered over TCP. */
	if (!tcp && number % 16 == 5) a[2] |= 2;
	/* The identifier is random, so no name may refer to it. */
	for (size_t i = 4; i + 1 < at; i++) if (a[i] >= 64 && !(a[i] & 63) && a[i + 1] < 2) a[i] = 3;
	return at;
}
static void serve(struct sockaddr_in *sa, int ready)
{
	int u = socket(AF_INET, SOCK_DGRAM, 0), t = socket(AF_INET, SOCK_STREAM, 0);
	unsigned char q[600], a[8000];
	prctl(PR_SET_PDEATHSIG, SIGKILL);
	setsockopt(t, SOL_SOCKET, SO_REUSEADDR, &(int){1}, 4);
	if (bind(u, (void *)sa, sizeof *sa) || bind(t, (void *)sa, sizeof *sa) || listen(t, 16)) { perror("server"); _exit(1); }
	if (write(ready, "", 1) != 1) _exit(1);
	for (;;) {
		struct pollfd p[2] = {{u, POLLIN, 0}, {t, POLLIN, 0}};
		poll(p, 2, -1);
		if (p[0].revents) {
			struct sockaddr_in from; socklen_t l = sizeof from;
			ssize_t n = recvfrom(u, q, sizeof q, 0, (void *)&from, &l);
			if (n > 16) sendto(u, a, reply(q, n, a, 0), 0, (void *)&from, l);
		}
		if (p[1].revents) {
			int c = accept(t, 0, 0); size_t got = 0; ssize_t r;
			while (got < 2 || got < q[0] * 256u + q[1] + 2) { r = read(c, q + got, sizeof q - got); if (r <= 0) break; got += r; }
			if (got > 18) {
				size_t n = reply(q + 2, got - 2, a + 2, 1), said = rnd(4) ? n : rnd(2) ? rnd(16) : n + rnd(9);
				a[0] = said >> 8; a[1] = said;
				size_t cut = 1 + rnd(n + 1);
				if (write(c, a, cut) > 0 && rnd(5)) { r = write(c, a + cut, n + 2 - cut); }
			}
			close(c);
		}
	}
}
static void bytes(const void *p, size_t n) { uint64_t d = 1469598103934665603u; const unsigned char *b = p; while (n--) d = (d ^ *b++) * 1099511628211u; printf(" %016lx", (unsigned long)d); }
static void host(struct hostent *h)
{
	printf(" h_errno %d", h ? 0 : h_errno);
	if (!h) return;
	printf(" [%s]", h->h_name);
	for (char **p = h->h_addr_list; *p; p++) bytes(*p, h->h_length);
}

int main(int argc, char **argv)
{
	int cases = argc > 1 ? atoi(argv[1]) : 1000, ready[2];
	struct sockaddr_in sa = {.sin_family = AF_INET, .sin_port = htons(53), .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	signal(SIGPIPE, SIG_IGN);
	if (pipe(ready)) return 2;
	int child = fork();
	if (!child) serve(&sa, ready[1]);
	if (read(ready[0], &(char){0}, 1) != 1) return 2;
	unsigned char *end = mmap(0, 2 * PAGE, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	if (end == MAP_FAILED || mprotect(end, PAGE, 3)) return 2;
	end += PAGE;
	static const int rooms[] = {8, 12, 20, 100, 511, 512, 513, 4000};
	for (int i = 0; i < cases; i++) {
		char name[80]; snprintf(name, sizeof name, "%d.t", i);
		int room = rooms[i % 8], type = i % 3 ? i % 2 ? 1 : 28 : 12;
		memset(end - PAGE, 0x33, PAGE); h_errno = 55; errno = 7;
		int r = res_query(name, 1, type, end - room, room);
		printf("%d query %d h_errno %d", i, r, h_errno);
		/* The identifier is random. */
		bytes(end - room - 8, 8); bytes(end - room + 2, r < 0 ? 0 : (r < room ? r : room) - 2);
		h_errno = 55; host(gethostbyname2(name, i % 2 ? AF_INET : AF_INET6));
		struct addrinfo hint = {.ai_socktype = SOCK_STREAM, .ai_flags = AI_CANONNAME}, *list = 0;
		r = getaddrinfo(name, 0, &hint, &list); printf(" info %d", r);
		if (!r) { printf(" [%s]", list->ai_canonname ? list->ai_canonname : ""); for (struct addrinfo *p = list; p; p = p->ai_next) bytes(p->ai_addr, p->ai_addrlen); freeaddrinfo(list); }
		struct sockaddr_in6 six = {.sin6_family = AF_INET6}; memcpy(six.sin6_addr.s6_addr, "\x20\1\xd\xb8", 4); memcpy(six.sin6_addr.s6_addr + 12, &i, 4);
		char text[300] = ""; r = getnameinfo((void *)&six, sizeof six, text, 300, 0, 0, 0); printf(" name %d [%s]", r, text);
		h_errno = 55; host(gethostbyaddr(&i, 4, AF_INET)); puts("");
	}
	/* Buffers shorter than the bytes that musl looks at. The page behind has no access; if a call
	 * reads there, it is repeated with the rest of the same answer behind the buffer. */
	struct sigaction act = {.sa_handler = fault, .sa_flags = SA_NODEFER};
	sigaction(SIGSEGV, &act, 0); sigaction(SIGBUS, &act, 0);
	int outside = 0;
	for (int room = 8; room >= 0; room--) for (int i = 0; i < 200; i++) {
		char name[80]; snprintf(name, sizeof name, "%d.t", i * 16);
		unsigned char full[600] = {0}; h_errno = 55;
		int r = res_query(name, 1, 1, full, 600);
		if (r < 0 && h_errno == TRY_AGAIN) continue;
		memset(end - PAGE, 0x33, PAGE);
		mprotect(end, PAGE, PROT_NONE);
		if (sigsetjmp(back, 1)) {
			outside++;
			mprotect(end, PAGE, PROT_READ | PROT_WRITE);
			memcpy(end - room, full, 12);
		}
		h_errno = 55; r = res_query(name, 1, 1, end - room, room);
		printf("room %d case %d = %d h_errno %d", room, i, r, h_errno);
		bytes(end - room - 8, 8); bytes(room > 2 ? end - room + 2 : end, room > 2 ? room - 2 : 0); puts("");
	}
	printf("outside %d\n", outside);
	/* Messages without bytes. The server does not answer, so each waits for its timeout. */
	for (int i = 0; i < 5; i++) {
		static const int lengths[] = {0, 0, 0, -1, -1}, sizes[] = {512, 20, 0, 512, 20};
		memset(end - PAGE, 0x33, PAGE); errno = 7;
		int r = res_send(i != 2 ? 0 : end, lengths[i], end - sizes[i], sizes[i]);
		printf("empty %d = %d errno %d", i, r, errno); bytes(end - 600, 600); puts("");
	}
	kill(child, SIGKILL);
	return 0;
}
