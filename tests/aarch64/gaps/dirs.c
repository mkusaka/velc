/* Directory streams, scandir and nftw. Entries that no common file system has
   and errors of getdents64 come from a seccomp filter, which turns the call into
   a signal; the handler answers in place of the kernel. */
#include "gaps.h"
#include <dirent.h>
#include <ftw.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <pthread.h>
#include <stddef.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <ucontext.h>

static struct step { int error; const char *name; int length, extra; } *plan;
static char long_name[1200];

/* One call gives one step: an error, or a record with a name of `length` bytes. */
static void answer(int sig, siginfo_t *info, void *context)
{
	ucontext_t *u = context; unsigned long *x = (unsigned long *)u->uc_mcontext.regs;
	struct step s = *plan; char *b = (char *)x[1];
	if (!s.name) { x[0] = -(long)s.error; if (s.error) plan++; return; }
	int size = (19 + s.length + 1 + s.extra + 7) & ~7;
	memset(b, 0x5a, size); struct dirent *d = (void *)b;
	d->d_ino = 7; d->d_off = 1000 + s.length; d->d_reclen = size; d->d_type = DT_REG;
	memcpy(b + 19, s.name, s.length); b[19 + s.length] = 0;
	x[0] = size; plan++;
}
static void filter(void)
{
	struct sock_filter f[] = {
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_getdents64, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_TRAP), BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW)};
	struct sock_fprog p = {4, f}; struct sigaction a = {.sa_sigaction = answer, .sa_flags = SA_SIGINFO};
	sigaction(SIGSYS, &a, 0); prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	if (prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &p)) { printf("no filter %d\n", errno); exit(9); }
}
static void entry(struct dirent *d, int e)
{
	if (!d) { printf("  end errno %d\n", e); return; }
	size_t n = strlen(d->d_name); printf("  <%.8s> %zu reclen %d off %lld errno %d\n", d->d_name, n, d->d_reclen, (long long)d->d_off, e);
}
static int by_length(const struct dirent **a, const struct dirent **b) { return (int)strlen((*a)->d_name) - (int)strlen((*b)->d_name); }
static int keep(const struct dirent *d) { errno = 5; return strlen(d->d_name) != 300; }
static void prepared(void)
{
	static struct step s[] = {{0, long_name, 1}, {0, long_name, 255}, {0, long_name, 256}, {0, long_name, 257}, {0, long_name, 300}, {0, long_name, 765}, {0, long_name, 1024},
		{0, "x", 1, 300}, {EINTR}, {0, "after", 5}, {EIO}, {ENOENT}, {0, "last", 4}, {0}};
	memset(long_name, 'n', sizeof long_name - 1);
	DIR *d = opendir("/"); plan = s;
	for (int i = 0; i < 17; i++) { errno = 0; struct dirent *e = readdir(d); entry(e, errno); printf("  tell %ld\n", telldir(d)); }
	R("closedir", closedir(d));
	puts("readdir_r"); d = opendir("/"); plan = s;
	for (int i = 0; i < 16; i++) { union { struct dirent d; char b[2100]; } b; struct dirent *r = (void *)&b + 1; memset(&b, 0x33, sizeof b); errno = 77; int e = readdir_r(d, &b.d, &r); int left = errno; printf("  result %d own %d", e, r == &b.d); entry(r == &b.d ? r : 0, left); }
	closedir(d);
	static struct step good[] = {{0, long_name, 700}, {0, long_name, 300}, {0, long_name, 2}, {0, "short", 5}, {ENOENT}}, bad[] = {{0, "a", 1}, {EIO}, {0}};
	struct dirent **l = 0; plan = good; int n; R("scandir", n = scandir("/", &l, keep, by_length));
	for (int i = 0; i < n; i++) entry(l[i], 0);
	plan = bad; l = (void *)1; R("scandir error", scandir("/", &l, 0, 0)); printf("list kept %d\n", l == (void *)1);
	plan = bad + 2; R("scandir empty", scandir("/", &l, 0, alphasort)); printf("list %d\n", !!l);
}

static int stop_at, count;
static int seen(const char *p, const struct stat *s, int kind, struct FTW *f)
{
	printf("  %s kind %d base %d level %d", p, kind, f->base, f->level);
	if (kind != FTW_NS) printf(" mode %o size %d", s->st_mode & S_IFMT, S_ISDIR(s->st_mode) ? 0 : (int)s->st_size);
	puts("");
	return ++count == stop_at ? 42 : 0;
}
static int plain(const char *p, const struct stat *s, int kind) { printf("  %s kind %d\n", p, kind); return ++count == stop_at ? -9 : 0; }
static int depth(const char *p, const struct stat *s, int kind, struct FTW *f) { count++; if (f->level > stop_at) stop_at = f->level; return 0; }
static void make(const char *path) { if (mkdir(path, 0700)) printf("mkdir %s %d\n", path, errno); }
static void trees(void)
{
	make("t"); make("t/one"); make("t/one/two"); put("t/one/two/file", "abc");
	/* No descriptor is left, or too few for the depth. */
	struct rlimit old, few; getrlimit(RLIMIT_NOFILE, &old);
	for (int n = 3; n < 8; n++) for (int flags = 0; flags < 9; flags += 8) { few = old; few.rlim_cur = n; setrlimit(RLIMIT_NOFILE, &few); count = stop_at = 0; printf("descriptors %d flags %d\n", n, flags); R(" nftw", nftw("t", seen, 9, flags)); }
	setrlimit(RLIMIT_NOFILE, &old); R("next descriptor", dup(1)); close(3);
	/* One entry in each directory: the order of more is the file system's. */
	make("links"); make("links/in"); symlink("..", "links/in/up");
	make("hang"); symlink("none", "hang/broken"); make("to"); symlink("../t/one", "to/dir"); make("tofile"); symlink("../t/one/two/file", "tofile/f");
	make("closed"); make("closed/no"); chmod("closed/no", 0); make("blind"); make("blind/b"); put("blind/b/x", ""); chmod("blind/b", 0600); make("loop"); symlink("self", "loop/self");
	static const char *const roots[] = {"t", "t/", "t//", "./t", "t/one", "t/one/", "t/one/two/file", "links", "links/in/up", "hang", "hang/broken", "to", "to/dir", "to/dir/", "tofile", "closed", "closed/no", "blind", "blind/b/x", "loop", "loop/self", "none", ""};
	for (int r = 0; r < 23; r++) {
		for (int flags = 0; flags < 16; flags++) { if (flags & FTW_CHDIR) continue; count = stop_at = 0; printf("nftw %s flags %d\n", roots[r], flags); R(" nftw", nftw(roots[r], seen, 9, flags)); }
		count = 0; printf("ftw %s\n", roots[r]); R(" ftw", ftw(roots[r], plain, 9));
	}
	for (int limit = -1; limit < 5; limit++) for (int flags = 0; flags < 9; flags += 8) { count = stop_at = 0; printf("limit %d flags %d\n", limit, flags); R(" nftw", nftw("t", seen, limit, flags)); }
	for (int stop = 1; stop < 6; stop++) for (int flags = 0; flags < 9; flags += 8) { count = 0; stop_at = stop; printf("stop %d flags %d\n", stop, flags); R(" nftw", nftw("t", seen, 5, flags)); count = 0; R(" ftw", ftw("t", plain, 5)); }
	/* Paths up to the limit. */
	char big[4200]; memset(big, '/', sizeof big);
	for (int n = 4090; n < 4099; n++) for (int flags = 0; flags < 9; flags += 8) { memset(big, '/', n); strcpy(big + n - 1, "t"); big[0] = '.'; count = stop_at = 0; printf("length %zu flags %d", strlen(big), flags); R(" nftw", nftw(big, depth, 9, flags)); printf(" calls %d level %d\n", count, stop_at); }
	chmod("closed/no", 0700); chmod("blind/b", 0700);
}
static DIR *shared; static unsigned char *times; static volatile int go;
static void *reader(void *p) { union { struct dirent d; char b[600]; } b; struct dirent *r; long n = 0; __atomic_add_fetch(&go, 1, __ATOMIC_SEQ_CST); while (go < 4); while (!readdir_r(shared, &b.d, &r) && r) { int k = atoi(r->d_name); if (r->d_name[0] == 'e') k = atoi(r->d_name + 1); else continue; if (k >= 0 && k < 3000) __atomic_add_fetch(times + k, 1, __ATOMIC_RELAXED); n++; } return (void *)n; }
static void together(void)
{
	char name[40]; make("many"); for (int i = 0; i < 3000; i++) { sprintf(name, "many/e%d", i); close(open(name, O_CREAT | O_WRONLY, 0600)); }
	int bad = 0;
	for (int round = 0; round < 40; round++) {
		pthread_t t[4]; times = calloc(3000, 1); shared = opendir("many"); go = 0;
		for (int i = 0; i < 4; i++) pthread_create(t + i, 0, reader, 0);
		for (int i = 0; i < 4; i++) pthread_join(t[i], 0);
		for (int i = 0; i < 3000; i++) bad += times[i] != 1;
		free(times); closedir(shared);
	}
	printf("entries not read exactly once %d\n", bad);
	for (int i = 0; i < 3000; i++) { sprintf(name, "many/e%d", i); unlink(name); }
	rmdir("many");
}
static void streams(void)
{
	R("opendir none", !!opendir("none")); R("opendir empty", !!opendir("")); R("opendir file", !!opendir("t/one/two/file")); R("opendir closed", !!opendir("closed/no"));
	int f = open("t/one/two/file", O_RDONLY), p = open("t", O_PATH | O_DIRECTORY), d = open("t", O_RDONLY | O_DIRECTORY), n = open("t/one/two/file", O_PATH);
	R("fdopendir -1", !!fdopendir(-1)); R("fdopendir closed", !!fdopendir(77)); R("fdopendir file", !!fdopendir(f)); R("fdopendir path", !!fdopendir(p)); R("fdopendir path of file", !!fdopendir(n));
	R("flags before", fcntl(d, F_GETFD)); DIR *s = fdopendir(d); R("flags after", fcntl(d, F_GETFD)); R("same", dirfd(s) == d); R("tell", telldir(s));
	int k = 0; while (readdir(s)) k++; printf("entries %d\n", k); R("again", !!readdir(s)); rewinddir(s); R("tell", telldir(s)); k = 0; while (readdir(s)) k++; printf("entries %d\n", k);
	seekdir(s, 0); R("seek 0", telldir(s)); seekdir(s, -5); R("seek -5", telldir(s)); k = 0; while (readdir(s)) k++; printf("entries %d\n", k);
	close(d); errno = 0; rewinddir(s); R("rewind closed", errno); R("read closed", !!readdir(s)); R("close closed", closedir(s));
	char b[600]; d = open("t", O_RDONLY); R("posix_getdents flags", posix_getdents(d, b, 600, 1)); R("posix_getdents small", posix_getdents(d, b, 3, 0)); R("posix_getdents", posix_getdents(d, b, 600, 0) > 40); R("posix_getdents end", posix_getdents(d, b, 600, 0)); R("posix_getdents -1", posix_getdents(-1, b, 600, 0));
}
int main(void)
{
	char dir[] = "/tmp/gapXXXXXX"; mkdtemp(dir); chdir(dir);
	trees(); streams(); together();
	chdir("/"); char cmd[60]; sprintf(cmd, "rm -r %s", dir); system(cmd);
	fflush(stdout); filter(); prepared();
	return 0;
}
