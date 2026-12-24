/* Runs as root of private user, mount, uts, network, pid and ipc namespaces. */
#include "gaps.h"
#include <linux/capability.h>
#include <sched.h>
#include <sys/acct.h>
#include <sys/auxv.h>
#include <sys/fanotify.h>
#include <sys/fsuid.h>
#include <sys/klog.h>
#include <sys/membarrier.h>
#include <sys/mount.h>
#include <sys/ptrace.h>
#include <sys/quota.h>
#include <sys/reboot.h>
#include <sys/swap.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <sys/utsname.h>
#include <time.h>
#include <pthread.h>
int pivot_root(const char *, const char *);
int capset(cap_user_header_t, const cap_user_data_t);
int capget(cap_user_header_t, cap_user_data_t);
int init_module(void *, unsigned long, const char *);
int delete_module(const char *, unsigned);
int stime(const time_t *);

static void *idle(void *p) { pause(); return p; }

int main(void)
{
	char dir[] = "/tmp/admXXXXXX", path[200];
	struct utsname u;
	if (!mkdtemp(dir)) return 9;
	R("mount tmpfs", mount("gap", dir, "tmpfs", MS_NOSUID, "size=1m"));
	snprintf(path, sizeof path, "%s/f", dir); put(path, "x");
	R("mount bad type", mount("x", dir, "nosuchfs", 0, 0));
	R("mount null", mount(0, "/nonexistent", 0, MS_REMOUNT, 0));
	R("umount busy flag", umount2(dir, 0x40000000));
	int hold = open(path, O_RDONLY);
	R("umount busy", umount(dir));
	close(hold);
	R("umount2 expire", umount2(dir, MNT_EXPIRE));
	R("umount", umount(dir));
	R("umount again", umount(dir));
	R("file gone", access(path, F_OK));
	rmdir(dir);
	R("pivot_root", pivot_root("/nonexistent", "/"));
	R("sethostname", sethostname("gap-host", 8)); R("setdomainname", setdomainname("gap-dom", 7));
	uname(&u); printf("uts %s %s\n", u.nodename, u.domainname);
	R("sethostname long", sethostname("x", 65)); R("sethostname neg", sethostname("x", -1)); R("setdomainname long", setdomainname("x", 65));
	R("unshare 0", unshare(0)); R("unshare uts", unshare(CLONE_NEWUTS)); R("unshare bad", unshare(1));
	int ns = open("/proc/self/ns/uts", O_RDONLY);
	R("setns", setns(ns, CLONE_NEWUTS)); R("setns type", setns(ns, CLONE_NEWNET)); R("setns bad", setns(-1, 0)); close(ns);
	R("setfsuid", setfsuid(0)); R("setfsuid -1", setfsuid(-1)); R("setfsgid", setfsgid(0)); R("setfsgid 77", setfsgid(77)); R("setfsgid -1", setfsgid(-1));
	struct __user_cap_header_struct h = {_LINUX_CAPABILITY_VERSION_3, 0};
	struct __user_cap_data_struct c[2];
	R("capget", capget(&h, c));
	c[0].effective &= ~(1u << CAP_NET_RAW); c[0].permitted &= ~(1u << CAP_NET_RAW);
	R("capset", capset(&h, c)); memset(c, 0, sizeof c); capget(&h, c);
	printf("caps %x %x %x\n", c[0].effective, c[0].permitted, c[1].permitted);
	c[0].permitted |= 1u << CAP_NET_RAW; R("capset raise", capset(&h, c)); h.version = 1; R("capset version", capset(&h, c));
	/* The kernel refuses these outside the initial user namespace. */
	R("acct", acct("/nonexistent")); R("acct off", acct(0));
	R("swapon", swapon("/nonexistent", 0)); R("swapoff", swapoff("/nonexistent"));
	R("reboot", reboot(0x1234)); R("vhangup", vhangup());
	R("init_module", init_module("x", 1, "")); R("delete_module", delete_module("nosuch", O_NONBLOCK));
	struct timeval tv = {1, 0}, bad = {1, 1000000}, neg = {1, -1};
	time_t when = 5;
	R("settimeofday", settimeofday(&tv, 0)); R("settimeofday null", settimeofday(0, 0)); R("settimeofday bad", settimeofday(&bad, 0));
	R("settimeofday neg", settimeofday(&neg, 0)); R("stime", stime(&when));
	R("klogctl bad", klogctl(99, 0, 0)); R("klogctl close", klogctl(0, 0, 0)); R("klogctl neg", klogctl(3, 0, -1));
	R("quotactl", quotactl(QCMD(Q_GETQUOTA, USRQUOTA), "/nonexistent", 0, 0)); R("quotactl sync", quotactl(QCMD(Q_SYNC, 9), 0, 0, 0));
	int f = fanotify_init(FAN_CLASS_CONTENT, 0); printf("fanotify content %d errno %d\n", f < 0, errno);
	f = fanotify_init(FAN_REPORT_FID, O_RDONLY); printf("fanotify fid %d errno %d\n", f < 0, errno);
	/* The 64-bit mask must reach the kernel intact. */
	R("fanotify_mark", fanotify_mark(f, FAN_MARK_ADD, FAN_CREATE | FAN_ONDIR, AT_FDCWD, "/tmp"));
	R("fanotify_mark mask", fanotify_mark(f, FAN_MARK_ADD, 1ull << 40, AT_FDCWD, "/tmp"));
	R("fanotify_mark fd", fanotify_mark(-1, FAN_MARK_ADD, FAN_CREATE, AT_FDCWD, "/tmp"));
	char probe[60]; snprintf(probe, sizeof probe, "/tmp/fanprobe"); put(probe, ""); unlink(probe);
	char ev[4096]; int got = f >= 0 ? read(f, ev, sizeof ev) : 0;
	printf("fanotify event %d\n", got > 0 && (((struct fanotify_event_metadata *)ev)->mask & FAN_CREATE)); close(f);
	union { struct file_handle h; char room[200]; } fh = {0}; int id = 0;
	R("name_to_handle_at small", name_to_handle_at(AT_FDCWD, "/tmp", &fh.h, &id, 0)); printf("needs %d\n", fh.h.handle_bytes > 0);
	fh.h.handle_bytes = 128; R("name_to_handle_at", name_to_handle_at(AT_FDCWD, "/tmp", &fh.h, &id, 0));
	R("name_to_handle_at flags", name_to_handle_at(AT_FDCWD, "/tmp", &fh.h, &id, 0x8000));
	R("open_by_handle_at bad", open_by_handle_at(-1, &fh.h, O_RDONLY));
	R("issetugid", issetugid());
	R("membarrier query", membarrier(MEMBARRIER_CMD_QUERY, 0) > 0); R("membarrier register", membarrier(MEMBARRIER_CMD_REGISTER_PRIVATE_EXPEDITED, 0));
	R("membarrier private", membarrier(MEMBARRIER_CMD_PRIVATE_EXPEDITED, 0)); R("membarrier bad", membarrier(1 << 30, 0)); R("membarrier flags", membarrier(0, 77));

	/* ptrace and process_vm. */
	static long shared = 0x1122334455667788; static long minus = -1;
	fflush(stdout);
	pid_t pid = fork();
	if (!pid) { ptrace(PTRACE_TRACEME, 0, 0, 0); raise(SIGSTOP); _exit((int)(shared & 0xff)); }
	int st; waitpid(pid, &st, 0); printf("stopped %x\n", st);
	R("peek", ptrace(PTRACE_PEEKDATA, pid, &shared, 0)); R("peek text", ptrace(PTRACE_PEEKTEXT, pid, &shared, 0)); R("peek -1", ptrace(PTRACE_PEEKDATA, pid, &minus, 0));
	R("peek bad", ptrace(PTRACE_PEEKDATA, pid, (void *)8, 0)); R("poke", ptrace(PTRACE_POKEDATA, pid, &shared, (void *)0x2a)); R("peek after", ptrace(PTRACE_PEEKDATA, pid, &shared, 0));
	long value = 0; struct iovec l = {&value, 8}, r = {&shared, 8}, hole = {(void *)8, 8};
	R("vm_readv", process_vm_readv(pid, &l, 1, &r, 1, 0)); printf("value %lx\n", value); value = 0x33;
	R("vm_writev", process_vm_writev(pid, &l, 1, &r, 1, 0)); R("vm_readv hole", process_vm_readv(pid, &l, 1, &hole, 1, 0)); R("vm_readv flags", process_vm_readv(pid, &l, 1, &r, 1, 1));
	R("vm_readv none", process_vm_readv(999999, &l, 1, &r, 1, 0));
	R("setoptions", ptrace(PTRACE_SETOPTIONS, pid, 0, PTRACE_O_EXITKILL)); R("cont", ptrace(PTRACE_CONT, pid, 0, 0)); waitpid(pid, &st, 0); printf("exit %x\n", st);
	R("ptrace none", ptrace(PTRACE_ATTACH, 999999, 0, 0));

	/* Thread affinity. */
	pthread_t t; pthread_create(&t, 0, idle, 0);
	cpu_set_t one, back; CPU_ZERO(&one); CPU_SET(0, &one);
	R("setaffinity thread", pthread_setaffinity_np(t, sizeof one, &one)); CPU_ZERO(&back);
	R("getaffinity thread", pthread_getaffinity_np(t, sizeof back, &back)); printf("cpus %d\n", CPU_COUNT(&back));
	R("setaffinity self", pthread_setaffinity_np(pthread_self(), sizeof one, &one)); CPU_ZERO(&one); R("setaffinity empty", pthread_setaffinity_np(t, sizeof one, &one));
	fflush(stdout); _exit(0);
}
