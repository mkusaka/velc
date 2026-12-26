#include "gaps.h"
#include <sched.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <pthread.h>
#include <sys/prctl.h>

static char stack[65536] __attribute__((aligned(16)));
static int cell, seen;
static int child(void *p) { seen = ((unsigned long)__builtin_frame_address(0) & 15) == 0; cell = *(int *)p + 1; return 300 + 7; }
static int copy(void *p) { cell = 99; errno = 5; void *m = malloc(100); int ok = m && getpid() == syscall(SYS_getpid) && gettid() == getpid(); free(m); return ok ? *(int *)p : 1; }
static int threads_in_child(void *p) { pthread_t t; void *r = 0; if (pthread_create(&t, 0, (void *(*)(void *))strlen, "four")) return 1; pthread_join(t, &r); (void)p; return (int)(long)r; }
static int ids(void *p) { int *slot = p; return *slot == gettid() ? 0 : 2; }
static volatile int done;
static void *actions(void *p) { struct sigaction a; while (!done) sigaction(SIGABRT, 0, &a); return p; }
static int action(void *p) { struct sigaction a; (void)p; return sigaction(SIGABRT, 0, &a); }

int main(void)
{
	int arg = 41, st; void *top = stack + sizeof stack; pid_t pid;
	pid = clone(child, top, CLONE_VM | CLONE_VFORK | SIGCHLD, &arg); R("wait", waitpid(pid, &st, 0) == pid); printf("vfork status %x cell %d aligned %d\n", st, cell, seen);
	cell = 0; pid = clone(child, top, CLONE_VM | SIGCHLD, &arg); R("wait", waitpid(pid, &st, 0) == pid); printf("vm status %x cell %d\n", st, cell);
	pid = clone(child, (char *)top - 8, CLONE_VM | SIGCHLD, &arg); waitpid(pid, &st, 0); printf("unaligned stack status %x aligned %d\n", st, seen);
	cell = 0; arg = 17; pid = clone(copy, top, SIGCHLD, &arg); waitpid(pid, &st, 0); printf("copy status %x cell %d\n", st, cell);
	pid = clone(copy, top, 0, &arg); R("no signal wait", waitpid(pid, &st, 0)); R("wclone", waitpid(pid, &st, __WCLONE) == pid); printf("status %x\n", st);
	pid = clone(threads_in_child, top, SIGCHLD, &arg); waitpid(pid, &st, 0); printf("thread in child %x\n", st);
	int *slots = mmap(0, 4096, 3, MAP_SHARED | MAP_ANONYMOUS, -1, 0);
	pid = clone(ids, top, CLONE_CHILD_SETTID | CLONE_PARENT_SETTID | SIGCHLD, slots + 1, slots, 0, slots + 1); waitpid(pid, &st, 0); printf("settid %x parent %d child %d\n", st, slots[0] == pid, slots[1] == pid);
	int pidfd = -1; pid = clone(child, top, CLONE_PIDFD | SIGCHLD, &arg, &pidfd); printf("pidfd %d\n", pidfd >= 0); waitpid(pid, &st, 0); close(pidfd);
	R("null fn", clone(0, top, SIGCHLD, 0) > 0); wait(&st); printf("null fn status %x\n", st & 0x7f); R("null stack", clone(child, 0, SIGCHLD, 0)); R("bad flags", clone(child, top, CLONE_THREAD, &arg)); R("bad flags 2", clone(child, top, CLONE_SIGHAND, &arg)); R("namespace mix", clone(child, top, CLONE_NEWNS | CLONE_FS | SIGCHLD, &arg));
	/* From a threaded process the child has a working libc. */
	pthread_t t; pthread_create(&t, 0, (void *(*)(void *))strlen, "x"); pthread_join(t, 0);
	arg = 17; pid = clone(copy, top, SIGCHLD, &arg); waitpid(pid, &st, 0); printf("after threads %x\n", st);
	printf("errno kept %d\n", (errno = 77, pid = clone(copy, top, SIGCHLD, &arg), waitpid(pid, &st, 0), errno));
	/* The child of a process whose other threads use the lock of abort. */
	pthread_t busy[2]; for (int i = 0; i < 2; i++) pthread_create(busy + i, 0, actions, 0);
	int stuck = 0; for (int i = 0; i < 300 && stuck < 2; i++) { pid = clone(action, top, SIGCHLD, 0);
		int wait = 0; while (!waitpid(pid, &st, WNOHANG) && wait++ < 10000) usleep(100);
		if (wait > 10000) { kill(pid, SIGKILL); waitpid(pid, &st, 0); } stuck += st != 0; }
	done = 1; for (int i = 0; i < 2; i++) pthread_join(busy[i], 0); printf("stuck %d\n", stuck);
}
