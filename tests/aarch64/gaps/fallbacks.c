/* What functions do when the kernel lacks a system call: a filter answers it
   with an error. Runs as root in private namespaces. */
#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <sched.h>
#include <stddef.h>
#include <sys/membarrier.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <sys/xattr.h>

/* Refuse one system call, or only those with one value of the argument. */
static void refuse(int number, int argument, unsigned value, int error)
{
	struct sock_filter f[] = {
		{BPF_LD | BPF_W | BPF_ABS, 0, 0, offsetof(struct seccomp_data, nr)}, {BPF_JMP | BPF_JEQ | BPF_K, 0, 3, number},
		{BPF_LD | BPF_W | BPF_ABS, 0, 0, offsetof(struct seccomp_data, args) + 8 * (argument < 0 ? 0 : argument)}, {BPF_JMP | (argument < 0 ? BPF_JA : BPF_JEQ | BPF_K), 0, argument < 0 ? 0 : 1, argument < 0 ? 0 : value},
		{BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ERRNO | error}, {BPF_RET | BPF_K, 0, 0, SECCOMP_RET_ALLOW}};
	struct sock_fprog p = {6, f};
	if (prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) || prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &p)) printf("no filter %d\n", errno);
}
static void run(const char *name, void (*f)(void), int number, int argument, unsigned value, int error)
{
	int status; printf("-- %s\n", name); fflush(stdout); pid_t pid = fork();
	if (!pid) { alarm(10); if (number >= 0) refuse(number, argument, value, error); f(); fflush(stdout); _exit(0); }
	waitpid(pid, &status, 0); printf("status %d\n", status);
}
static void with(const char *name, void (*f)(void), int number) { char l[64]; run(name, f, -1, 0, 0, 0); snprintf(l, sizeof l, "%s without %d", name, number); run(l, f, number, -1, 0, ENOSYS); }

static const char *const paths[] = {"file", "dir", "link", "dangling", "missing", "", "file/x", "secret", "secret/inner"};
static int mode_of(const char *p) { struct stat s; return lstat(p, &s) ? -errno : (int)(s.st_mode & 07777); }
static void modes(void)
{
	static const int flags[] = {0, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH, 1, AT_SYMLINK_FOLLOW, -1}; char l[80]; int d = open("dir", O_PATH);
	for (int i = 0; i < 7; i++) for (int k = 0; k < 7; k++) for (int m = 0600; m <= 0777; m += 0177) { snprintf(l, sizeof l, "fchmodat %s %#x %o", paths[i], flags[k], m); R(l, fchmodat(AT_FDCWD, paths[i], m, flags[k])); R(l, mode_of(paths[i])); }
	R("fchmodat dir fd", fchmodat(d, "inside", 0640, AT_SYMLINK_NOFOLLOW)); R("mode", mode_of("dir/inside")); R("fchmodat bad fd", fchmodat(77, "inside", 0640, AT_SYMLINK_NOFOLLOW)); R("lchmod", lchmod("link", 0600)); R("lchmod", lchmod("file", 0604)); R("mode", mode_of("file")); R("next descriptor", dup(0) - d);
}
static void access_all(void)
{
	static const int flags[] = {0, AT_EACCESS, AT_SYMLINK_NOFOLLOW, AT_EACCESS | AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, 1}; static const int ids[][2] = {{0, 0}, {1000, 0}, {0, 1000}, {1000, 1000}}; char l[96];
	for (int u = 0; u < 4; u++) for (int g = 0; g < 4; g++) {
		fflush(stdout); int status; pid_t pid = fork(); if (pid) { waitpid(pid, &status, 0); printf("ids %d %d status %d\n", u, g, status); continue; }
		alarm(5); setresgid(ids[g][0], ids[g][1], 0); setresuid(ids[u][0], ids[u][1], 0); sigset_t before, after; sigprocmask(SIG_BLOCK, 0, &before); int next = dup(0); close(next);
		for (int i = 0; i < 9; i++) for (int k = 0; k < 6; k++) for (int m = 0; m < 9; m += 1 + (m == 4) * 3) { snprintf(l, sizeof l, "access %d %d %s %#x %d", u, g, paths[i], flags[k], m); R(l, faccessat(AT_FDCWD, paths[i], m, flags[k])); }
		for (int i = 0; i < 9; i++) { R("eaccess", eaccess(paths[i], R_OK)); R("euidaccess", euidaccess(paths[i], X_OK)); R("access", access(paths[i], W_OK)); } int d = open("dir", O_PATH | O_CLOEXEC); R("access dir fd", faccessat(d, "inside", R_OK, AT_EACCESS)); R("access bad fd", faccessat(77, "inside", R_OK, AT_EACCESS)); close(d);
		R("no child left", waitpid(-1, &status, WNOHANG | __WALL)); sigprocmask(SIG_BLOCK, 0, &after); printf("mask kept %d descriptors kept %d ids kept %d\n", !memcmp(&before, &after, 8), dup(0) == next, getuid() == ids[u][0] && geteuid() == ids[u][1] && getgid() == ids[g][0] && getegid() == ids[g][1]);
		struct rlimit none = {next, next}; setrlimit(RLIMIT_NOFILE, &none); R("access without descriptors", faccessat(AT_FDCWD, "file", R_OK, AT_EACCESS)); fflush(stdout); _exit(0);
	}
}
static void vectors(void)
{
	char a[8] = "abcd", b[8] = "efgh", back[32]; struct iovec v[2] = {{a, 4}, {b, 4}}; int f = open("data", O_RDWR | O_CREAT | O_TRUNC, 0600), ap = open("data", O_RDWR | O_APPEND), p[2]; pipe(p);
	R("pwrite", pwrite(f, "0123456789", 10, 0)); R("pwritev", pwritev(f, v, 2, 5)); R("pwritev2", pwritev2(f, v, 2, 20, 0)); R("pwritev2 at -1", pwritev2(f, v, 1, -1, 0)); R("position", lseek(f, 0, SEEK_CUR)); R("pwritev2 flag", pwritev2(f, v, 2, 0, RWF_DSYNC)); R("pwritev2 bad", pwritev2(f, v, 2, 0, 1 << 30));
	R("preadv2", preadv2(f, v, 2, 1, 0)); printf("%.4s %.4s\n", a, b); R("preadv2 at -1", preadv2(f, v, 1, -1, 0)); printf("%.4s\n", a); R("preadv2 flag", preadv2(f, v, 2, 0, RWF_HIPRI)); R("preadv2 bad", preadv2(f, v, 2, 0, 1 << 30)); R("preadv2 pipe", preadv2(p[0], v, 2, 0, 0));
	R("pwrite append", pwrite(ap, "XY", 2, 1)); R("pwritev append", pwritev(ap, v, 2, 3)); R("size", lseek(f, 0, SEEK_END)); R("pwrite pipe", pwrite(p[1], "a", 1, 0)); R("pwritev pipe", pwritev(p[1], v, 2, 0)); R("pwrite -1", pwrite(f, "a", 1, -1)); R("pwritev -1", pwritev(f, v, 2, -1)); R("pwrite fd", pwrite(-1, "a", 1, 0)); R("pwritev fd", pwritev(77, v, 2, 0));
	ssize_t n = pread(f, back, 32, 0); for (int i = 0; i < n; i++) printf("%02x", back[i]); printf("\n");
}
static void stats(void)
{
	static const int flags[] = {0, AT_SYMLINK_NOFOLLOW, AT_EMPTY_PATH, AT_NO_AUTOMOUNT, 0x4000, 0x2000, 1}; char l[80]; int d = open("dir", O_PATH), o = open("file", O_PATH);
	for (int i = 0; i < 9; i++) for (int k = 0; k < 7; k++) { struct statx x; memset(&x, 0x5a, sizeof x); snprintf(l, sizeof l, "statx %s %#x", paths[i], flags[k]); R(l, statx(AT_FDCWD, paths[i], flags[k], STATX_BASIC_STATS, &x)); printf("%x %o %u %u %u %llu %d\n", x.stx_mask & STATX_BASIC_STATS, x.stx_mode, x.stx_nlink, x.stx_uid, x.stx_gid, S_ISREG(x.stx_mode) ? (long long)x.stx_size : 0, x.stx_mtime.tv_nsec < 1000000000 && x.stx_ino != 0); }
	struct statx x; struct stat s; R("statx empty fd", statx(o, "", AT_EMPTY_PATH, STATX_BASIC_STATS, &x)); R("statx bad fd", statx(77, "", AT_EMPTY_PATH, STATX_BASIC_STATS, &x)); R("statx dir fd", statx(d, "inside", 0, STATX_BASIC_STATS, &x)); R("fstat path fd", fstat(o, &s)); R("size", s.st_size); R("fstatat empty", fstatat(o, "", &s, AT_EMPTY_PATH)); R("fstat bad", fstat(77, &s)); R("fstat -1", fstat(-1, &s)); R("fstatat cwd", fstatat(AT_FDCWD, "", &s, AT_EMPTY_PATH)); R("fstatat empty flag", fstatat(o, "", &s, AT_EMPTY_PATH | AT_SYMLINK_NOFOLLOW));
	/* The kernel reports a bad address; the library does not read it. */
	R("stat address", stat((char *)1, &s)); R("lstat address", lstat((char *)1, &s)); R("stat null", stat(0, &s)); R("fstatat address", fstatat(AT_FDCWD, (char *)1, &s, AT_NO_AUTOMOUNT)); R("fstatat address flag", fstatat(d, (char *)1, &s, AT_EMPTY_PATH | AT_SYMLINK_NOFOLLOW)); R("access address", access((char *)1, 0)); R("chmod address", chmod((char *)1, 0)); R("eaccess address", eaccess((char *)1, 0)); R("fchmodat address", fchmodat(AT_FDCWD, (char *)1, 0, AT_SYMLINK_NOFOLLOW)); R("statx address", statx(AT_FDCWD, (char *)1, 0, STATX_BASIC_STATS, &x));
}
static void path_descriptors(void)
{
	int o = open("file", O_PATH), d = open("dir", O_PATH), l = open("link", O_PATH | O_NOFOLLOW); char b[64];
	R("fchmod", fchmod(o, 0611)); R("mode", mode_of("file")); R("fchmod link", fchmod(l, 0611)); R("fchmod bad", fchmod(77, 0611)); R("fchmod -1", fchmod(-1, 0611)); R("fchown", fchown(o, 5, 6)); struct stat s; stat("file", &s); printf("owner %u %u\n", s.st_uid, s.st_gid); R("fchown link", fchown(l, 7, 8)); lstat("link", &s); printf("link owner %u %u\n", s.st_uid, s.st_gid); R("fchown bad", fchown(77, 5, 6));
	R("fchdir", fchdir(d)); R("inside", access("inside", 0)); R("fchdir up", chdir("..")); R("fchdir file", fchdir(o)); R("fchdir bad", fchdir(77)); R("fsync", fsync(o)); R("futimens", futimens(o, 0)); R("fgetxattr", fgetxattr(o, "user.a", b, 64)); R("read", read(o, b, 1)); chmod("file", 0644); chown("file", 0, 0);
}
static void execute(void)
{
	extern char **environ; char *argv[] = {"fallbacks", "exec", 0}; int f = open("/proc/self/exe", O_RDONLY | O_CLOEXEC), t = open("file", O_RDONLY), status;
	R("fexecve text", fexecve(t, argv, environ)); R("fexecve bad", fexecve(77, argv, environ)); R("fexecve -1", fexecve(-1, argv, environ)); fflush(stdout); pid_t p = fork(); if (!p) { fexecve(f, argv, environ); printf("failed %d\n", errno); fflush(stdout); _exit(3); } waitpid(p, &status, 0); printf("exec %d\n", status);
}
static void barrier(void)
{
	R("register", membarrier(MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED, 0)); R("expedited", membarrier(MEMBARRIER_CMD_PRIVATE_EXPEDITED, 0)); R("flags", membarrier(MEMBARRIER_CMD_PRIVATE_EXPEDITED, 5)); R("global", membarrier(MEMBARRIER_CMD_GLOBAL, 0)); R("bad", membarrier(1 << 20, 0));
}
static void control(void)
{
	int f = open("file", O_RDONLY), s; R("owner", fcntl(f, F_SETOWN, getpid())); printf("owner is self %d\n", fcntl(f, F_GETOWN) == getpid()); R("owner group", fcntl(f, F_SETOWN, -getpgrp())); printf("owner is group %d\n", fcntl(f, F_GETOWN) == -getpgrp()); R("owner bad", fcntl(77, F_GETOWN));
	s = fcntl(f, F_DUPFD_CLOEXEC, 50); printf("dup %d %d errno %d\n", s, s < 0 ? 0 : fcntl(s, F_GETFD), s < 0 ? errno : 0); R("dup bad", fcntl(77, F_DUPFD_CLOEXEC, 50)); R("dup negative", fcntl(f, F_DUPFD_CLOEXEC, -1)); R("dup large", fcntl(f, F_DUPFD_CLOEXEC, 1 << 30));
}
static void times(void)
{
	struct timespec t[2] = {{100, 5}, {200, 6}}, o[2] = {{1, UTIME_OMIT}, {2, UTIME_OMIT}}, n[2] = {{1, UTIME_NOW}, {2, UTIME_NOW}}, b[2] = {{1, -1}, {2, 0}}; int f = open("file", O_RDONLY);
	R("utimensat", utimensat(AT_FDCWD, "file", t, 0)); R("nofollow", utimensat(AT_FDCWD, "link", t, AT_SYMLINK_NOFOLLOW)); R("omit", utimensat(AT_FDCWD, "missing", o, 0)); R("now", utimensat(AT_FDCWD, "file", n, 0)); R("bad", utimensat(AT_FDCWD, "file", b, 0)); R("futimens", futimens(f, t)); R("null", utimensat(AT_FDCWD, "file", 0, 0)); R("null path", utimensat(f, 0, t, 0)); R("null path cwd", utimensat(AT_FDCWD, 0, t, 0)); struct timeval v[2] = {{5, 6}, {7, 8}}, w[2] = {{5, 1000000}, {7, 8}}; R("futimesat", futimesat(AT_FDCWD, "file", v)); R("futimesat bad", futimesat(AT_FDCWD, "file", w)); R("utimes bad", utimes("file", w)); R("futimes", futimes(f, v)); R("lutimes", lutimes("link", v));
	struct stat s; stat("file", &s); printf("%lld %ld %lld %ld\n", (long long)s.st_atim.tv_sec, s.st_atim.tv_nsec, (long long)s.st_mtim.tv_sec, s.st_mtim.tv_nsec);
}

int main(int argc, char **argv)
{
	if (argc > 1) return 0; /* started by execute() */
	setvbuf(stdout, 0, _IOFBF, 1 << 16); umask(022); char place[] = "/tmp/gapXXXXXX"; if (!mkdtemp(place) || chdir(place)) return 1; chmod(".", 0755);
	put("file", "text"); chmod("file", 0644); mkdir("dir", 0755); put("dir/inside", "x"); chmod("dir/inside", 0600); symlink("file", "link"); symlink("nothing", "dangling"); mkdir("secret", 0700); put("secret/inner", "x");
	with("modes", modes, SYS_fchmodat2); chmod("dir", 0755); chmod("file", 0644); with("access", access_all, SYS_faccessat2); with("vectors", vectors, SYS_pwritev2); with("vectors", vectors, SYS_preadv2); run("vectors unsupported", vectors, SYS_pwritev2, -1, 0, EOPNOTSUPP);
	with("stats", stats, SYS_statx); path_descriptors(); with("execute", execute, SYS_execveat); with("barrier", barrier, SYS_membarrier); with("control", control, -2); run("control old owner", control, SYS_fcntl, 1, F_GETOWN_EX, EINVAL); run("control old dup", control, SYS_fcntl, 1, F_DUPFD_CLOEXEC, EINVAL); with("times", times, SYS_utimensat);
	char all[80]; snprintf(all, sizeof all, "rm -r %s", place); chdir("/"); system(all); return 0;
}
