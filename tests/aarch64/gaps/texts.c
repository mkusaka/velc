/* Small parsers of network/ and misc/ for every short text of an alphabet. */
#include "gaps.h"
#include <arpa/inet.h>
#include <arpa/nameser.h>
#include <dirent.h>
#include <fmtmsg.h>
#include <grp.h>
#include <libgen.h>
#include <mntent.h>
#include <netdb.h>
#include <netinet/ether.h>
#include <pwd.h>
#include <resolv.h>
#include <shadow.h>
#include <strings.h>
#include <sys/sysinfo.h>

static unsigned sum; static long calls;
static void add(const void *p, size_t n) { const unsigned char *b = p; while (n--) sum = (sum ^ *b++) * 16777619u; }
static void add_int(long v) { add(&v, sizeof v); }
static void add_text(const char *s) { if (s) add(s, strlen(s) + 1); else add_int(-7); }
static void result(const char *what) { printf("%s: %ld calls sum %08x\n", what, calls, sum); sum = 0; calls = 0; }

/* Every text of up to `most` bytes of the alphabet. A line for each length and
   first byte, so that a difference has a place. */
static void sweep(const char *what, const char *alphabet, int most, void (*f)(char *))
{
	int k = strlen(alphabet), at[12]; char s[13];
	for (int n = 0; n <= most; n++) {
		memset(at, 0, sizeof at);
		for (;;) {
			for (int i = 0; i < n; i++) s[i] = alphabet[at[i]]; s[n] = 0; f(s); calls++;
			int i = n - 1; while (i >= 0 && ++at[i] == k) at[i--] = 0;
			if (i <= 0) { char name[40]; sprintf(name, "%s %d %c", what, n, n ? s[0] : '-'); result(name); if (i < 0) break; }
		}
	}
}
static void v4(char *s)
{
	struct in_addr a; memset(&a, 0x55, 4); add_int(inet_aton(s, &a)); add(&a, 4); add_int(inet_addr(s)); add_int(inet_network(s));
	memset(&a, 0x55, 4); int r = inet_pton(AF_INET, s, &a); add_int(r); if (r > 0) add(&a, 4);
}
static void v6(char *s) { unsigned char a[16]; memset(a, 0x55, 16); int r = inet_pton(AF_INET6, s, a); add_int(r); if (r > 0) { char t[46]; add(a, 16); add_text(inet_ntop(AF_INET6, a, t, 46)); } }
static void ether(char *s) { struct ether_addr a; char t[80]; sprintf(t, "%s:2:3:4:5:6", s); void *r = ether_aton_r(t, &a); add_int(!!r); if (r) add(&a, 6); sprintf(t, "1:2:3:4:5:%s", s); r = ether_aton_r(t, &a); add_int(!!r); if (r) { add(&a, 6); add_text(ether_ntoa(&a)); } }
static void path(char *s) { char t[13]; strcpy(t, s); add_text(basename(t)); add(t, strlen(s) + 1); strcpy(t, s); add_text(dirname(t)); add(t, strlen(s) + 1); }
static void digits(char *s) { add_int(a64l(s)); }
static void sub(char *s)
{
	static char *const keys[] = {"a", "ab", "", "b", 0}; char t[13], *p = t, *v; strcpy(t, s);
	for (int i = 0; i < 15 && *p; i++) { v = (void *)1; add_int(getsubopt(&p, keys, &v)); add_int(p - t); if (v == (void *)1) add_int(-1); else if (v) { add_int(v - t); add_text(v); } else add_int(-2); }
	add(t, strlen(s) + 1);
}
static void option(char *s) { struct mntent m = {"d", "/", "t", s, 1, 2}; for (int i = 0; i < 4; i++) { char *r = hasmntopt(&m, (const char *[]){"a", "ab", "b", ""}[i]); add_int(r ? r - s : -1); } }
static void mount_line(char *s)
{
	char t[60], b[60]; sprintf(t, "%s /m t o 1 2\nnext /n t o\n", s); FILE *f = fmemopen(t, strlen(t), "r"); struct mntent m;
	for (int i = 0; i < 3; i++) { struct mntent *r = getmntent_r(f, &m, b, 60); add_int(!!r); if (r) { add_text(r->mnt_fsname); add_text(r->mnt_dir); add_text(r->mnt_type); add_text(r->mnt_opts); add_int(r->mnt_freq); add_int(r->mnt_passno); } }
	fclose(f);
}
static void shadow_line(char *s)
{
	char t[60]; sprintf(t, "n:p:%s:2:3:4:5:6:7\n", s); FILE *f = fmemopen(t, strlen(t), "r"); struct spwd *p = fgetspent(f); add_int(!!p);
	if (p) { add_text(p->sp_namp); add_text(p->sp_pwdp); add_int(p->sp_lstchg); add_int(p->sp_min); add_int(p->sp_max); add_int(p->sp_warn); add_int(p->sp_inact); add_int(p->sp_expire); add_int(p->sp_flag); }
	fclose(f);
}
static void wire(char *s)
{
	/* The name and the end of the message at every place. */
	int n = strlen(s); unsigned char m[13]; for (int i = 0; i < n; i++) m[i] = s[i] == 'z' ? 0 : s[i] == 'P' ? 0xc0 : s[i];
	char out[260]; for (int at = 0; at < n; at++) { add_int(dn_skipname(m + at, m + n)); memset(out, 0x55, 260); int r = dn_expand(m, m + n, m + at, out, 256); add_int(r); if (r >= 0) add_text(out); }
}
static void written(void)
{
	char *b = 0; size_t n = 0; FILE *f = open_memstream(&b, &n); char *members[] = {"a", "", "c", 0}, *none[] = {0};
	struct passwd p = {"n", "p", 4294967295u, 0, "g", "d", "s"}; struct group g = {"n", "p", 4294967295u, members}, h = {"n", "", 0, none};
	R("putpwent", putpwent(&p, f)); R("putgrent", putgrent(&g, f)); R("putgrent", putgrent(&h, f));
	for (int k = 0; k < 4; k++) { struct spwd s = {k & 1 ? "n" : 0, k & 2 ? "p" : 0, k - 1, -1, 0, 99999, -1, 1L << 40, k ? -1 : 7}; R("putspent", putspent(&s, f)); }
	struct mntent m = {"d", "/a b", "t", "o,p", 3, -4}; R("addmntent", addmntent(f, &m)); fclose(f); printf("%s", b); free(b);
	f = fopen("/dev/full", "w"); setvbuf(f, 0, _IONBF, 0); R("full", putpwent(&p, f)); R("full", putgrent(&g, f)); fclose(f);
}
int main(void)
{
	sweep("v4", "019.x8", 6, v4); sweep("v4 signs", "1-+ .\t", 5, v4); sweep("v6", "1f:.g", 7, v6); sweep("ether", "0fxg: -", 4, ether); sweep("path", "/a.", 8, path); sweep("a64l", "./0Az!", 6, digits); sweep("subopt", "ab,=", 7, sub); sweep("mount option", "ab,=", 6, option);
	sweep("mount line", "a\\041# \t", 4, mount_line); sweep("shadow", "09-+ :", 4, shadow_line); sweep("wire", "\1\2azP.", 6, wire);
	static const char *const many[] = {"4294967295", "4294967296", "0x100000000", "1.2.3.256", "1.2.65536", "1.16777216", "255.255.65535", "99999999999999999999", "037777777777", "1.2.3.4.5", "1.2.3.4 x"};
	for (int i = 0; i < 11; i++) { char t[60]; strcpy(t, many[i]); v4(t); result(many[i]); sprintf(t, "::%s", many[i]); v6(t); result(t); sprintf(t, "1:2:3:4:5:6:%s", many[i]); v6(t); result(t); }
	/* Every pattern of zero groups, and all sizes of the output. */
	for (int k = 0; k < 256; k++) { unsigned char a[16] = {0}; for (int i = 0; i < 8; i++) if (k >> i & 1) { a[2 * i] = k & 1 ? 0xab : 0; a[2 * i + 1] = 0xc; } char t[60]; for (int n = 0; n < 48; n++) { memset(t, 0x55, 60); errno = 0; char *r = (char *)inet_ntop(AF_INET6, a, t, n); add_int(!!r); add_int(errno); if (r) add_text(t); } calls++; }
	result("zero groups");
	{ unsigned char a[16] = {[10] = 255, 255, 1, 2, 3, 4}; char t[50]; S("mapped", inet_ntop(AF_INET6, a, t, 50)); a[10] = 0; a[11] = 0; S("compatible", inet_ntop(AF_INET6, a, t, 50)); for (int n = 0; n < 17; n++) S("v4 size", inet_ntop(AF_INET, "\377\377\377\377", t, n)); S("family", inet_ntop(AF_UNIX, a, t, 50)); R("family", inet_pton(AF_UNIX, "1", t)); }
	for (int k = 0; k < 64; k++) { struct in_addr a = inet_makeaddr(1u << (k & 31), k < 32 ? 1u << k / 2 : 0xffffffff); add(&a, 4); add_int(inet_lnaof(a)); add_int(inet_netof(a)); add_text(inet_ntoa(a)); calls++; } result("classes");
	for (int k = -64; k < 64; k++) { long v = k < 0 ? -(1L << (k + 64)) : 1L << k; add_int(ffs(v)); add_int(ffsl(v)); add_int(ffsll(v)); add_text(l64a(v)); add_text(l64a(v - 1)); add_int(htonl(v)); add_int(ntohs(v)); calls++; } result("words");
	for (int k = -15; k < 15; k++) { S("gai", gai_strerror(k)); S("h", hstrerror(k)); }
	S("basename", basename(0)); S("dirname", dirname(0));
	written();
	dup2(1, 2); setvbuf(stdout, 0, _IONBF, 0);
	static const char *const verbs[] = {0, "", "label", "text:label", "label:label", "nosuch", "action:tag:severity:label:text", "labels", ":"};
	for (int v = 0; v < 9; v++) { if (verbs[v]) setenv("MSGVERB", verbs[v], 1); else unsetenv("MSGVERB"); for (int k = 0; k < 8; k++) R("fmtmsg", fmtmsg(MM_PRINT, k & 1 ? "a:b" : 0, k - 1, k & 2 ? "text" : 0, k & 4 ? "act" : 0, k & 1 ? "tag" : 0)); }
	h_errno = 1; herror("with"); h_errno = 9; herror(0); herror("");
	for (int k = 0; k < 3; k++) setservent(k), sethostent(k), setnetent(k); R("getservent", !!getservent()); R("gethostent", !!gethostent()); R("getnetent", !!getnetent()); R("getnetbyname", !!getnetbyname("loopback")); R("getnetbyaddr", !!getnetbyaddr(127, AF_INET)); R("getspent", !!getspent()); R("lckpwdf", lckpwdf()); R("ulckpwdf", ulckpwdf()); R("gethostid", gethostid());
	endservent(); endhostent(); endnetent(); setspent(); endspent(); R("reads", ntohl(0x01020304) == htonl(0x01020304) && ntohs(0x0102) == htons(0x0102));
	{ struct ether_addr a = {{0, 1, 0xab, 0xcd, 0xe, 255}}; char b[40], h[40]; S("ether_ntoa_r", ether_ntoa_r(&a, b)); R("ether_aton", !!ether_aton("1:2:3:4:5:6")); R("ether_line", ether_line("1:2:3:4:5:6 host", &a, h)); R("ether_ntohost", ether_ntohost(h, &a)); R("ether_hostton", ether_hostton("host", &a)); }
	{ char one[300], two[300]; struct dirent *a = (void *)one, *b = (void *)two; static const char *const n[] = {"a1", "a10", "a2", "a02", "a", ""}; for (int i = 0; i < 6; i++) for (int j = 0; j < 6; j++) { strcpy(a->d_name, n[i]); strcpy(b->d_name, n[j]); int r = versionsort((void *)&a, (void *)&b), q = alphasort((void *)&a, (void *)&b); add_int((r > 0) - (r < 0)); add_int((q > 0) - (q < 0)); calls++; } result("order"); }
	{ R("nprocs", get_nprocs() == sysconf(_SC_NPROCESSORS_ONLN)); R("nprocs_conf", get_nprocs_conf() == sysconf(_SC_NPROCESSORS_CONF)); R("phys", get_phys_pages() == sysconf(_SC_PHYS_PAGES)); R("avphys", get_avphys_pages() > 0); R("getpagesize", getpagesize()); }
	{ char t[] = "/tmp/gapXXXXXXend", u[] = "/tmp/gapXXXXXX", w[] = "/tmp/gapXXXXX", x[] = "XXXXXX"; int f = mkstemps(t, 3); printf("mkstemps %d %d %s\n", f >= 0, !!strstr(t, "X"), t + 14); unlink(t); close(f); f = mkostemps(t, 3, 0); printf("again %d %d\n", f, errno); f = mkostemp(u, O_CLOEXEC | O_APPEND); printf("mkostemp %d %x\n", fcntl(f, F_GETFD), fcntl(f, F_GETFL) & O_APPEND); unlink(u); close(f); R("short", mkstemps(w, 0)); R("suffix", mkstemps(x, 1)); R("suffix", mkstemps(x, -1)); }
	setprotoent(1); for (struct protoent *p; (p = getprotoent());) printf("%s %d %s\n", p->p_name, p->p_proto, p->p_aliases[0] ? p->p_aliases[0] : "-"); for (int k = -1; k < 300; k++) { struct protoent *p = getprotobynumber(k); add_text(p ? p->p_name : 0); if (p) add_int(getprotobyname(p->p_name)->p_proto); calls++; } result("protocols"); R("none", !!getprotobyname("IP")); R("none", !!getprotobyname("")); endprotoent();
	return 0;
}
