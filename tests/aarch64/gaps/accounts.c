/* User and group lookup with and without a name service cache daemon. The
   daemon here is a child that logs each request and sends prepared bytes. */
#include "gaps.h"
#include <grp.h>
#include <pthread.h>
#include <pwd.h>
#include <stddef.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/un.h>

struct answer { int len, hold; unsigned char bytes[600]; };
static struct shared { struct answer answer[2]; volatile int served; int stop; char log[4000]; volatile int used; } *shared;
static int swapped;

static void word(struct answer *a, uint32_t w) { if (swapped) w = __builtin_bswap32(w); memcpy(a->bytes + a->len, &w, 4); a->len += 4; }
static void bytes(struct answer *a, const char *s, int n) { memcpy(a->bytes + a->len, s, n); a->len += n; }
static struct answer *fresh(void)
{
	shared->used = 0; shared->log[0] = 0; shared->served = 0; memset(shared->answer, 0, sizeof shared->answer);
	/* A daemon of the other byte order closes the first connection. */
	return shared->answer + swapped;
}
static struct answer *user(int found, const char *name, const char *pass, int uid, int gid, const char *gecos, const char *dir, const char *shell)
{
	struct answer *a = fresh(); const char *s[] = {name, pass, gecos, dir, shell};
	word(a, 2); word(a, found); word(a, strlen(name) + 1); word(a, strlen(pass) + 1); word(a, uid); word(a, gid);
	for (int i = 2; i < 5; i++) word(a, strlen(s[i]) + 1);
	for (int i = 0; i < 5; i++) bytes(a, s[i], strlen(s[i]) + 1);
	return a;
}
static struct answer *people(int found, const char *name, const char *pass, int gid, int count, const char *const *m)
{
	struct answer *a = fresh();
	word(a, 2); word(a, found); word(a, strlen(name) + 1); word(a, strlen(pass) + 1); word(a, gid); word(a, count);
	for (int i = 0; i < count; i++) word(a, strlen(m[i]) + 1);
	bytes(a, name, strlen(name) + 1); bytes(a, pass, strlen(pass) + 1);
	for (int i = 0; i < count; i++) bytes(a, m[i], strlen(m[i]) + 1);
	return a;
}
static struct answer *initial(int found, int count, const uint32_t *ids)
{
	struct answer *a = fresh(); word(a, 2); word(a, found); word(a, count);
	for (int i = 0; i < count && i < 100; i++) word(a, ids[i]);
	return a;
}
static void serve(int fd)
{
	for (;;) {
		int c = accept(fd, 0, 0); if (c < 0) _exit(1);
		unsigned char b[600]; int n = recv(c, b, 12, MSG_WAITALL), w[3] = {0}; memcpy(w, b, 12);
		int want = w[0] == 2 ? w[2] : (int)__builtin_bswap32(w[2]);
		if (n == 12 && want > 0 && want < 580) n += recv(c, b + 12, want, MSG_WAITALL);
		int at = shared->used; at += snprintf(shared->log + at, 60, " [%d %d %d ", w[0], w[1], w[2]);
		for (int i = 12; i < n && at < 3900; i++) at += snprintf(shared->log + at, 5, b[i] > 32 && b[i] < 127 ? "%c" : "\\%d", b[i]);
		shared->used = at + snprintf(shared->log + at, 3, "]");
		struct answer *a = shared->answer + (shared->served++ & 1);
		if (a->len) send(c, a->bytes, a->len, MSG_NOSIGNAL);
		if (a->hold) { char x; recv(c, &x, 1, 0); }
		close(c);
	}
}
static void requests(void) { usleep(2000); printf("   requests%s\n", shared->log); shared->used = 0; shared->log[0] = 0; shared->served = 0; }
static void show_pw(const char *what, struct passwd *p, int e)
{
	if (p) printf("%s: %s:%s:%u:%u:%s:%s:%s errno %d\n", what, p->pw_name, p->pw_passwd, p->pw_uid, p->pw_gid, p->pw_gecos, p->pw_dir, p->pw_shell, e);
	else printf("%s: none errno %d\n", what, e);
}
static void show_gr(const char *what, struct group *g, int e)
{
	if (!g) { printf("%s: none errno %d\n", what, e); return; }
	printf("%s: %s:%s:%u:", what, g->gr_name, g->gr_passwd, g->gr_gid);
	for (char **m = g->gr_mem; *m; m++) printf("%s,", *m);
	printf(" errno %d\n", e);
}
#define PW(x) do { errno = 77; struct passwd *p_ = (x); show_pw(#x, p_, errno); if (shared) requests(); } while (0)
#define GR(x) do { errno = 77; struct group *p_ = (x); show_gr(#x, p_, errno); if (shared) requests(); } while (0)
static void lists(const char *name, gid_t gid)
{
	for (int cap = 0; cap < 12; cap += cap < 3 ? 1 : 4) {
		gid_t l[12]; memset(l, 0x55, sizeof l); int n = cap; errno = 77;
		int r = getgrouplist(name, gid, l, &n), e = errno;
		printf("getgrouplist %s cap %d = %d n %d errno %d:", name, cap, r, n, e); for (int i = 0; i < 12; i++) printf(" %d", (int)l[i]);
		puts(""); if (shared) requests();
	}
}
/* The least buffer that the reentrant functions accept. */
static void sizes(const char *name, int id, int group)
{
	static char buf[2000]; int last = -2; void *res;
	for (int size = 0; size < 1500; size++) {
		struct passwd p; struct group g; res = 0; errno = 77; shared->served = 0;
		int r = group ? name ? getgrnam_r(name, &g, buf, size, (void *)&res) : getgrgid_r(id, &g, buf, size, (void *)&res)
			: name ? getpwnam_r(name, &p, buf, size, (void *)&res) : getpwuid_r(id, &p, buf, size, (void *)&res);
		int e = errno, k = r * 1000 + e + (res ? 1000000 : 0);
		if (k != last) { printf("size %d: %d errno %d found %d\n", size, r, e, !!res); if (res) group ? show_gr("  r", &g, 0) : show_pw("  r", &p, 0); }
		last = k; shared->used = 0;
	}
	requests();
}
static void basic(void)
{
	PW(getpwnam("root")); PW(getpwnam("nobody-here")); PW(getpwuid(0)); PW(getpwuid(4294967295)); PW(getpwuid(1234567890)); PW(getpwnam(""));
	GR(getgrnam("root")); GR(getgrnam("nobody-here")); GR(getgrgid(0)); GR(getgrgid(77)); GR(getgrnam("two"));
	lists("user", 5); lists("nobody-here", 9); lists("", 1);
	char buf[600]; struct passwd p; struct group g; void *res = &p;
	R("getpwnam_r none", getpwnam_r("nobody-here", &p, buf, 600, (void *)&res)); R("  result", !!res);
	R("getgrnam_r none", getgrnam_r("nobody-here", &g, buf, 600, (void *)&res)); R("  result", !!res);
	for (int n = 0; (errno = 77, res = getpwent()); n++) show_pw("next", res, errno); printf("end %d\n", errno); endpwent();
	for (int n = 0; (errno = 77, res = getgrent()); n++) show_gr("next", res, errno); printf("end %d\n", errno); endgrent();
}
static int listener(int type)
{
	struct sockaddr_un a = {AF_UNIX, "/var/run/nscd/socket"}; unlink(a.sun_path);
	int fd = socket(AF_UNIX, type, 0); if (bind(fd, (void *)&a, sizeof a) || type == SOCK_STREAM && listen(fd, 8)) { printf("no socket %d\n", errno); exit(9); }
	return fd;
}
static const char *const some[] = {"one", "", "three"};
static void daemon_cases(void)
{
	const uint32_t ids[] = {5, 100, 101, 102, 0, 4000000000u};
	for (swapped = 0; swapped < 2; swapped++) {
		printf("## byte order %d\n", swapped);
		user(1, "remote", "pw", 700, 701, "Re Mote", "/home/r", "/bin/x"); PW(getpwnam("remote")); PW(getpwuid(700)); PW(getpwnam("other")); PW(getpwuid(3)); PW(getpwnam("root")); sizes("remote", 0, 0); sizes(0, 700, 0);
		user(1, "remote", "", 700, 701, "", "", ""); PW(getpwnam("remote"));
		user(0, "remote", "pw", 700, 701, "a", "b", "c"); PW(getpwnam("remote")); PW(getpwuid(700));
		people(1, "team", "x", 800, 3, some); GR(getgrnam("team")); GR(getgrgid(800)); GR(getgrgid(801)); sizes("team", 0, 1);
		people(1, "team", "x", 800, 0, some); GR(getgrnam("team")); sizes(0, 800, 1);
		people(0, "team", "x", 800, 1, some); GR(getgrnam("team"));
		initial(1, 6, ids); lists("user", 5); lists("remote", 5); initial(1, 0, ids); lists("user", 5); initial(0, 3, ids); lists("user", 5);
	}
	/* musl compares the converted length of the key, so only long keys are retried. */
	char key[300]; memset(key, 'k', 299); swapped = 1;
	static const int lengths[] = {125, 126, 127, 128, 200, 253, 254, 255, 256, 257};
	for (int i = 0; i < 10; i++) { key[lengths[i]] = 0; user(1, key, "pw", 7, 8, "g", "d", "s"); printf("key of %d\n", lengths[i]); PW(getpwnam(key)); const uint32_t few[] = {5, 6, 7}; initial(1, 3, few); gid_t l[9]; int n = 9; errno = 0; R("list", getgrouplist(key, 5, l, &n)); requests(); key[lengths[i]] = 'k'; }
	swapped = 0;
	puts("## damaged answers");
	static const int fields[] = {0, 1, 2, 3, 4, 5, 6, 7, 8}; static const int values[] = {0, 1, 3, -1, -100, INT32_MAX, 1 << 24};
	for (int f = 0; f < 9; f++) for (int v = 0; v < 7; v++) {
		struct answer *a = user(1, "remote", "pw", 700, 701, "Re Mote", "/home/r", "/bin/x"); memcpy(a->bytes + 4 * f, values + v, 4); printf("user word %d = %d\n", f, values[v]);
		/* Sizes near the limit would allocate gigabytes. */
		if (values[v] == INT32_MAX && f > 1 && f != 4 && f != 5) continue;
		PW(getpwnam("remote"));
		if (f > 5) continue;
		a = people(1, "team", "x", 800, 3, some); memcpy(a->bytes + 4 * f, values + v, 4); GR(getgrnam("team"));
		if (f > 2) continue;
		a = initial(1, 6, ids); memcpy(a->bytes + 4 * f, values + v, 4); lists("user", 5);
	}
	for (int cut = 0; cut < 70; cut += 3) {
		struct answer *a = user(1, "remote", "pw", 700, 701, "Re Mote", "/home/r", "/bin/x"); if (cut < a->len) a->len = cut; PW(getpwnam("remote"));
		a = people(1, "team", "x", 800, 3, some); if (cut < a->len) a->len = cut; GR(getgrnam("team"));
		a = initial(1, 6, ids); if (cut < a->len) a->len = cut; gid_t l[9]; int n = 9; errno = 0; R("cut list", getgrouplist("user", 5, l, &n)); requests();
	}
	for (int at = 36; at < 65; at++) { struct answer *a = user(1, "remote", "pw", 700, 701, "Re Mote", "/home/r", "/bin/x"); a->bytes[at] ^= a->bytes[at] ? a->bytes[at] : 'x'; PW(getpwnam("remote")); }
	for (int at = 24; at < 54; at++) { struct answer *a = people(1, "team", "x", 800, 3, some); a->bytes[at] ^= a->bytes[at] ? a->bytes[at] : 'x'; if (at < 36 && at % 4 == 3) continue; GR(getgrnam("team")); }
	char name[300]; memset(name, 'n', 299); name[299] = 0;
	for (int n = 254; n < 260; n++) { user(1, "remote", "pw", 7, 7, "", "", ""); name[n] = 0; errno = 0; printf("name of %d: %d", n, !!getpwnam(name)); printf(" errno %d\n", errno); requests(); name[n] = 'n'; }
	initial(1, 6, ids); R("initgroups", initgroups("user", 5));
}
static int fired; static void gone(void *p) { (void)p; fired++; }
static void *cancelled(void *p)
{
	int k = (int)(size_t)p, n = 12; gid_t l[12]; char buf[900]; struct passwd w; struct group g; void *res;
	pthread_cleanup_push(gone, 0); pthread_cancel(pthread_self());
	switch (k) {
	case 0: getpwnam("remote"); break; case 1: getpwuid_r(700, &w, buf, 900, (void *)&res); break; case 2: getgrnam("team"); break;
	case 3: getgrgid_r(800, &g, buf, 900, (void *)&res); break; case 4: getgrouplist("user", 5, l, &n); break; case 5: getpwent(); break;
	case 6: initgroups("user", 5); break; case 7: getpwnam("root"); break; case 8: getgrent(); break;
	}
	pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, 0); pthread_cleanup_pop(0); return "returned";
}
static void cancels(void)
{
	for (long k = 0; k < 9; k++) { pthread_t t; void *r; fired = 0; pthread_create(&t, 0, cancelled, (void *)k); pthread_join(t, &r); printf("cancel %ld: %s cleanup %d\n", k, r == PTHREAD_CANCELED ? "cancelled" : (char *)r, fired); setpwent(); setgrent(); if (shared) requests(); }
}

int main(void)
{
	alarm(200); setvbuf(stdout, 0, _IOLBF, 0);
	/* The first byte of a line is never a separator, whether a colon or a zero. */
	static const char users[] = ":x:11:12:g:d:s\n::13:14:g:d:s\n:::15:16:g:d:s\n\0a:x:17:18:g:d:s\n\0:x:19:20:g:d:s\n\0\0:x:21:22:g:d:s\n\na\0b:x:23:24:g:d:s\nc:x:25:26:\0:d:s\n\0",
		groups[] = ":x:11:user\n::12:user\n:::13:user\n\0a:x:14:user\n\0:x:15:user\n\0\0:x:16:user\n\na\0b:x:17:user\nc:x:18:user\0,b\nd:x:19:\0user\n\0";
	int out = open("/etc/passwd", O_CREAT | O_WRONLY, 0644); write(out, users, sizeof users - 1); close(out);
	out = open("/etc/group", O_CREAT | O_WRONLY, 0644); write(out, groups, sizeof groups - 1); close(out);
	puts("## strange lines"); basic(); PW(getpwnam(":")); PW(getpwnam(":x")); PW(getpwnam("::")); PW(getpwnam("a")); GR(getgrnam("")); GR(getgrnam(":")); GR(getgrnam(":x")); GR(getgrnam("::")); GR(getgrnam("a"));
	for (int id = 11; id < 27; id++) { PW(getpwuid(id)); GR(getgrgid(id)); }
	FILE *f = fopen("/etc/passwd", "r"); for (struct passwd *w; (w = fgetpwent(f));) show_pw("file", w, 0); fclose(f);
	f = fopen("/etc/group", "r"); for (struct group *w; (w = fgetgrent(f));) show_gr("file", w, 0); fclose(f);
	put("/etc/passwd", "root:x:0:0:root:/root:/bin/sh\nbad line\nuser:x:5:5:U Ser:/:/bin/sh\nnum:x:5z:5:::\n:odd:1:2:3:4:5\nlast:x:9:9:::");
	put("/etc/group", "root:x:0:\nnone:x:77:\ntwo:x:78:user,root\nbad:x\nthree:x:100:a,user,b,c,d\n:odd:79:user\nfour:x:101:root,user,x,y,z,w,v");
	puts("## no directory"); basic(); cancels();
	mkdir("/var/run/nscd", 0755);
	puts("## no socket"); basic();
	int fd = listener(SOCK_STREAM); close(fd); puts("## refused"); basic();
	fd = listener(SOCK_DGRAM); puts("## wrong type"); basic(); close(fd);
	unlink("/var/run/nscd/socket"); put("/var/run/nscd/socket", ""); puts("## not a socket"); basic();
	unlink("/var/run/nscd/socket"); symlink("socket", "/var/run/nscd/socket"); puts("## loop"); basic(); unlink("/var/run/nscd/socket");
	shared = mmap(0, sizeof *shared, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	fd = listener(SOCK_STREAM); fflush(stdout); pid_t p = fork(); if (!p) serve(fd);
	close(fd); daemon_cases();
	user(1, "remote", "pw", 700, 701, "", "", ""); cancels();
	/* Without the local files the daemon still answers for groups of a user only. */
	unlink("/etc/passwd"); unlink("/etc/group"); puts("## no files");
	user(1, "remote", "pw", 700, 701, "", "", ""); basic();
	mkdir("/etc/passwd", 0755); mkdir("/etc/group", 0755); puts("## directories"); basic();
	kill(p, SIGKILL); waitpid(p, 0, 0);
	return 0;
}
