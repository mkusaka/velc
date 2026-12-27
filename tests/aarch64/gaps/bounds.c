/* Small functions that write into an array of the caller, at every size, and
 * the search of execvp. Bytes that must not change are printed too. */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <locale.h>
#include <netdb.h>
#include <pty.h>
#include <pwd.h>
#include <resolv.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

static void hex(const void *p, size_t n) { for (size_t i = 0; i < n; i++) printf("%02x", ((const unsigned char *)p)[i]); }

static void configuration(void)
{
	for (int k = -1; k < 1160; k += k == 8 ? 1100 : 1) for (int n = 0; n < 18; n++) {
		char b[20]; memset(b, '~', sizeof b); errno = 0;
		size_t r = confstr(k, n ? b : 0, n);
		printf("confstr %d %d %zu %d ", k, n, r, errno); hex(b, sizeof b); printf("\n");
	}
}

static void wide(void)
{
	static const uint32_t v[] = { 0, 1, 0x41, 0x01010101, 0xffffffff, 0x80808080, 0x01010100, 0x80000000, 0xfefefeff };
	for (int i = 0; i < 9; i++) for (int n = 0; n < 40; n++) {
		wchar_t b[44]; memset(b, 0x5a, sizeof b);
		int same = wmemset(b + 1, v[i], n) == b + 1;
		uint64_t h = 0; for (int k = 0; k < 44; k++) h = h * 1000003 + (uint32_t)b[k];
		wchar_t *f = wmemchr(b, v[i], 44); wchar_t *g = wmemchr(b, 0x5a5a5a5a, n + 1);
		printf("wide %x %d %d %llx %d %d\n", v[i], n, same, (unsigned long long)h, f ? (int)(f - b) : -1, g ? (int)(g - b) : -1);
	}
}

/* The peer sees the bytes that were sent and how many descriptors came. */
static void messages(void)
{
	int s[2]; socketpair(AF_UNIX, SOCK_DGRAM, 0, s);
	static const int plans[][4] = { { 0 }, { 1 }, { 2 }, { 1, 1 }, { 3, 1, 2 }, { 5, 0, 1 }, { 30 }, { 1, 1, 1, 1 } };
	for (int fill = 0; fill < 2; fill++) for (int p = 0; p < 8; p++) {
		union { struct cmsghdr h; char b[1200]; } c; memset(&c, fill ? 0xff : 0, sizeof c);
		size_t at = 0;
		for (int k = 0; k < 4; k++) if (plans[p][k]) {
			struct cmsghdr *h = (void *)(c.b + at);
			h->cmsg_len = CMSG_LEN(4 * plans[p][k]); h->cmsg_level = SOL_SOCKET; h->cmsg_type = SCM_RIGHTS;
			for (int i = 0; i < plans[p][k]; i++) memcpy(CMSG_DATA(h) + 4 * i, &(int){ 1 }, 4);
			at += CMSG_SPACE(4 * plans[p][k]);
		}
		if (fill) memset(c.b + at, 0xee, sizeof c - at);
		char d[8] = "abcdefg"; struct iovec v = { d, 5 };
		struct msghdr m = { .msg_iov = &v, .msg_iovlen = 1, .msg_control = at ? c.b : 0, .msg_controllen = at };
		if (fill) { memset((char *)&m + offsetof(struct msghdr, msg_iovlen) + 4, 0xff, 4); }
		errno = 0; ssize_t r = sendmsg(s[0], &m, MSG_DONTWAIT);
		printf("sendmsg %d %d %zd %d", fill, p, r, errno);
		char in[16]; union { struct cmsghdr h; char b[1200]; } g; struct iovec w = { in, 16 };
		struct msghdr q = { .msg_iov = &w, .msg_iovlen = 1, .msg_control = g.b, .msg_controllen = sizeof g };
		errno = 0; r = recvmsg(s[1], &q, MSG_DONTWAIT);
		int fds = 0;
		if (r >= 0) for (struct cmsghdr *h = CMSG_FIRSTHDR(&q); h; h = CMSG_NXTHDR(&q, h)) for (size_t i = 0; i < (h->cmsg_len - CMSG_LEN(0)) / 4; i++) {
			int fd; memcpy(&fd, CMSG_DATA(h) + 4 * i, 4); close(fd); fds++;
		}
		printf(" recvmsg %zd %d %d %x\n", r, errno, fds, r < 0 ? 0 : q.msg_flags);
	}
	static char large[1100];
	for (int n = 1055; n < 1059; n++) {
		struct cmsghdr *h = (void *)large; h->cmsg_len = 7;
		struct iovec v = { "x", 1 }; struct msghdr m = { .msg_iov = &v, .msg_iovlen = 1, .msg_control = large, .msg_controllen = n };
		errno = 0; printf("sendmsg control %d %zd %d\n", n, sendmsg(s[0], &m, MSG_DONTWAIT), errno);
		recv(s[1], large, 1, MSG_DONTWAIT);
	}
	for (int bad = -1; bad < 5; bad++) for (int n = 0; n < 5; n++) {
		struct mmsghdr b[5]; struct iovec v[5]; char d[5][4];
		memset(b, 0xff, sizeof b);
		for (int i = 0; i < 5; i++) { memset(d[i], 'a' + i, 4); v[i] = (struct iovec){ i == bad ? (void *)8 : d[i], i + 1 > 4 ? 4 : i + 1 };
			b[i].msg_hdr.msg_name = 0; b[i].msg_hdr.msg_namelen = 0; b[i].msg_hdr.msg_iov = v + i; b[i].msg_hdr.msg_iovlen = 1; b[i].msg_hdr.msg_control = 0; b[i].msg_hdr.msg_controllen = 0; b[i].msg_len = 99; }
		errno = 0; int r = sendmmsg(s[0], b, n, MSG_DONTWAIT);
		printf("sendmmsg %d %d %d %d", bad, n, r, errno); for (int i = 0; i < 5; i++) printf(" %u", b[i].msg_len);
		if (bad >= 0) v[bad].iov_base = d[bad];
		for (int i = 0; i < 5; i++) b[i].msg_len = 77;
		errno = 0; r = recvmmsg(s[1], b, 5, MSG_DONTWAIT, 0);
		printf(" recvmmsg %d %d", r, r < 0 ? errno : 0); for (int i = 0; i < 5; i++) printf(" %u", b[i].msg_len); printf("\n");
	}
}

static void terminals(void)
{
	int m, s; char full[100]; struct stat st;
	if (openpty(&m, &s, 0, 0, 0)) { printf("no terminal\n"); return; }
	int high = fcntl(s, F_DUPFD, 517);
	size_t n = strlen(ttyname(s) ? ttyname(s) : "");
	ttyname_r(s, full, sizeof full);
	for (int k = 0; k < 40; k++) {
		char b[44]; memset(b, '~', sizeof b);
		int r = ttyname_r(k & 1 ? high : s, b, k);
		int right = !r && !strcmp(b, full);
		printf("ttyname_r %d %d %d tail %d\n", (int)(k - n), r, right, b[k] == '~' && b[43] == '~');
	}
	static const size_t most[] = { SIZE_MAX, SIZE_MAX / 2 + 1, SIZE_MAX / 2, SIZE_MAX / 16, 1UL << 32 | 100 };
	time_t zero = 0; struct tm *day = gmtime(&zero);
	for (int k = 0; k < 5; k++) {
		char b[100]; wchar_t w[100]; memset(b, 0, sizeof b);
		int r = ttyname_r(s, b, most[k]);
		printf("largest %d ttyname_r %d %d", k, r, !strcmp(b, full));
		size_t l = strftime(b, most[k], "%F %a", day); printf(" strftime %zu %s", l, b);
		l = wcsftime(w, most[k], L"%F %a", day); printf(" wcsftime %zu %ls", l, w);
		struct hostent h, *e = 0; int code = 0; _Alignas(8) char room[600];
		r = gethostbyname_r("10.1.2.3", &h, room, most[k], &e, &code);
		printf(" gethostbyname_r %d %d %s", r, !!e, e ? e->h_name : "");
		struct passwd p, *pe = 0; r = getpwuid_r(0, &p, room, most[k], &pe);
		printf(" getpwuid_r %d %s", r, pe ? pe->pw_dir : "");
		struct group g, *ge = 0; r = getgrgid_r(0, &g, room, most[k], &ge);
		printf(" getgrgid_r %d %s", r, ge ? ge->gr_name : "");
		setenv("LOGNAME", "somebody", 1); r = getlogin_r(b, most[k]);
		printf(" getlogin_r %d %s\n", r, b);
	}
	for (int utf = 0; utf < 2; utf++) for (int k = 0; k < 5; k++) for (int cut = 0; cut < 3; cut++) {
		setlocale(LC_CTYPE, utf ? "C.UTF-8" : "C");
		static const char text[] = "a\xc3\xa9\xe3\x81\x82z"; static const wchar_t units[] = L"a\u00e9\u3042z";
		char b[40]; wchar_t w[40]; memset(b, '~', sizeof b); memset(w, 0x5a, sizeof w);
		const char *p = text; const wchar_t *q = units; mbstate_t m = { 0 };
		size_t l = mbsnrtowcs(w, &p, cut == 1 ? 3 : most[k], cut == 2 ? 2 : most[k], &m);
		printf("largest %d %d %d mbsnrtowcs %zu %d ", utf, k, cut, l, p ? (int)(p - text) : -1); hex(w, sizeof w);
		l = wcsnrtombs(b, &q, cut == 1 ? 3 : most[k], cut == 2 ? 2 : most[k], 0);
		printf(" wcsnrtombs %zu %d ", l, q ? (int)(q - units) : -1); hex(b, sizeof b);
		memset(b, '~', sizeof b); memset(w, 0x5a, sizeof w);
		l = mbstowcs(w, text, most[k]); printf(" mbstowcs %zu ", l); hex(w, sizeof w);
		l = wcstombs(b, units, most[k]); printf(" wcstombs %zu ", l); hex(b, sizeof b); printf("\n");
	}
	setlocale(LC_CTYPE, "C");
	errno = 0; printf("ttyname_r pipe %d bad %d\n", (pipe((int[2]){ 0 }), ttyname_r(open("/dev/null", 0), full, 100)), ttyname_r(-1, full, 100));
}

/* One line for 64 texts: a digest of what came back and of the whole buffer. */
static void addresses(void)
{
	static const char *const words[] = { "0", "1", "ffff", ":", "::", ".", "255", "256", "10", "abcd", "1:2:3:4:5:6:7:8", "1.2.3.4", "00", "g", "12345", ":1", "F", "01" };
	uint32_t seed = 7; uint64_t h = 0;
	#define ANY(n) ((seed = seed * 1103515245 + 12345) >> 16) % (n)
	#define ADD(p, n) for (size_t z = 0; z < (n); z++) h = (h ^ ((const unsigned char *)(p))[z]) * 1099511628211u
	for (int i = 0; i < 64 * 500; i++) {
		char text[200] = ""; unsigned char b[24];
		for (int k = ANY(10); k >= 0; k--) strcat(text, words[ANY(18)]);
		if (i % 64 == 9) memmove(text + 60, text, 60), memset(text, '0', 60);
		for (int f = 0; f < 3; f++) {
			memset(b, 0x5a, sizeof b); errno = 0;
			int r = inet_pton((int[]){ AF_INET, AF_INET6, 77 }[f], text, b);
			ADD(&r, 4); ADD(&errno, 4); ADD(b, 24);
		}
		unsigned char a[16]; for (int k = 0; k < 16; k++) a[k] = ANY(3) ? 0 : ANY(3) ? ANY(256) : 0xff;
		if (i % 5 == 1) memset(a, 0, 10), a[10] = a[11] = 0xff;
		for (int f = 0; f < 3; f++) for (int cap = i % 3; cap < 48; cap += 3) {
			char out[50]; memset(out, 0x5a, sizeof out); errno = 0;
			int r = inet_ntop((int[]){ AF_INET, AF_INET6, 77 }[f], a, out, cap) == out;
			if (cap || r) ADD(out, 50);
			ADD(&r, 4); ADD(&errno, 4);
		}
		if (i % 64 == 63) printf("addresses %d %016llx\n", i / 64, (unsigned long long)h);
	}
	static const char *const names[] = { "", ".", "a", "example.org", "example.org.", "a..b", "x.y.z.w", 0 };
	for (int n = 0; names[n]; n++) for (int cap = -1; cap < 40; cap++) for (int kind = -1; kind < 257; kind += 129) {
		unsigned char q[44]; memset(q, 0x5a, sizeof q);
		int r = res_mkquery(kind == 128 ? 16 : 0, names[n], 1, kind, 0, 0, 0, q, cap);
		if (r > 0) q[0] = q[1] = 0;
		printf("question %s %d %d %d ", names[n], cap, kind, r); hex(q, sizeof q); printf("\n");
	}
}

static void execute(const char *what, const char *path, const char *file)
{
	fflush(stdout);
	int p[2]; pipe(p);
	pid_t pid = vfork();
	if (!pid) {
		dup2(p[1], 1);
		char *argv[] = { "zero", "one", 0 };
		extern char **environ; static char set[20000]; static char *env[] = { set, "MARK=1", 0 };
		snprintf(set, sizeof set, "PATH=%s", path ? path : "");
		environ = path ? env : env + 1;
		errno = 0; execvp(file, argv);
		int e = errno; write(1, &(char){ 'E' }, 1); _exit(e);
	}
	close(p[1]); char b[200]; int st, n = read(p[0], b, 199); if (n < 0) n = 0; b[n] = 0; close(p[0]);
	waitpid(pid, &st, 0); printf("execvp %s: %d %s\n", what, WEXITSTATUS(st), b[0] == 'E' ? "failed" : b);
}

static void put(const char *name, const char *text, int mode)
{
	int fd = open(name, O_CREAT | O_WRONLY | O_TRUNC, 0700); write(fd, text, strlen(text)); fchmod(fd, mode); close(fd);
}

static void commands(void)
{
	char dir[] = "/tmp/gapXXXXXX", what[100]; mkdtemp(dir); chdir(dir);
	mkdir("a", 0700); mkdir("b", 0700); mkdir("c", 0700); mkdir("c/tool", 0700);
	put("a/tool", "#!/bin/sh\necho a $0 $1\n", 0600); put("b/tool", "#!/bin/sh\necho b $0 $1\n", 0700); put("here", "#!/bin/sh\necho here $0\n", 0700); put("a/plain", "echo plain\n", 0700);
	static const char *paths[] = { 0, "", ":", "a", "b", "a:b", "b:a", "c:b", "c", "none:b", "none", "a:none", "here:b", "b/:b", ":b", "b:", "a::b", "::::", "./b", "b:none:a" };
	static const char *files[] = { "tool", "here", "", "b/tool", "./here", "a/tool", "absent", "plain", "/absent", "." };
	for (int p = 0; p < 20; p++) for (int f = 0; f < 10; f++) {
		snprintf(what, sizeof what, "[%s] %s", paths[p] ? paths[p] : "-", files[f]); execute(what, paths[p], files[f]);
	}
	static char path[9000], name[300];
	for (int n = 254; n < 258; n++) { memset(name, 'x', n); name[n] = 0; snprintf(what, sizeof what, "name %d", n); execute(what, "b:a", name); }
	static const int sizes[] = { 380, 381, 382, 383, 384, 385, 386, 1000, 4090, 4093, 4094, 4095, 4096, 4097, 5000 };
	for (int i = 0; i < 15; i++) {
		int n = sizes[i];
		memset(path, '/', n); memcpy(path, "./", 2); strcpy(path + n - 1, "b"); snprintf(what, sizeof what, "one of %d", n); execute(what, path, "tool");
		strcpy(path + n, ":b"); snprintf(what, sizeof what, "one of %d and b", n); execute(what, path, "tool");
		memset(path, ':', n); strcpy(path + n, "b"); snprintf(what, sizeof what, "%d empty and b", n); if (n < 400) execute(what, path, "tool");
	}
	chdir("/"); char cmd[100]; snprintf(cmd, sizeof cmd, "/bin/rm -rf %s", dir); fflush(stdout); system(cmd);
}

/* A last header without data, with garbage in its padding. CMSG_NXTHDR of musl
   ends one header early there, so its padding goes to the kernel: EINVAL. */
static void padding(void)
{
	int s[2]; socketpair(AF_UNIX, SOCK_DGRAM, 0, s);
	for (int before = 0; before < 3; before++) {
		union { struct cmsghdr h; char b[200]; } c; memset(&c, 0xff, sizeof c);
		size_t at = 0;
		for (int k = 0; k <= before; k++) {
			struct cmsghdr *h = (void *)(c.b + at); int n = k < before ? 4 : 0;
			h->cmsg_len = CMSG_LEN(n); h->cmsg_level = SOL_SOCKET; h->cmsg_type = SCM_RIGHTS;
			memcpy(CMSG_DATA(h), &(int){ 1 }, n); at += CMSG_SPACE(n);
		}
		struct iovec v = { "x", 1 }; struct msghdr m = { .msg_iov = &v, .msg_iovlen = 1, .msg_control = c.b, .msg_controllen = at };
		errno = 0; printf("after %d %zd %d\n", before, sendmsg(s[0], &m, MSG_DONTWAIT), errno);
	}
}

int main(int argc, char **argv)
{
	if (argc > 1) { padding(); return 0; }
	configuration(); wide(); messages(); addresses(); terminals(); commands();
	return 0;
}
