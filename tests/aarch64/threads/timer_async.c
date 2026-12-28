/* A SIGEV_THREAD function sets the asynchronous cancel type and returns, and another
 * thread asks to cancel it at about that time. A request that comes after the function
 * must not end the thread that owns the timer. In musl it can (M102): pthread_cleanup_pop
 * takes the cleanup away before the type is reset. So only velc has to report 0.
 *
 * The same holds for a timer that the kernel refuses: musl cancels the new thread
 * before that has answered, and then waits for ever. */
#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
enum { CALLS = 40000 };
static pthread_t owner;
static int calls, returns, open_, stop;
static void call(union sigval v) {
	unsigned n = __atomic_add_fetch(&calls, 1, __ATOMIC_SEQ_CST);
	(void)v;
	owner = pthread_self();
	pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, 0);
	__atomic_store_n(&open_, 1, __ATOMIC_SEQ_CST);
	/* The request needs some time; the end of the function moves over it. */
	for (volatile unsigned i = n * 37 % 4000; i; i--);
	__atomic_add_fetch(&returns, 1, __ATOMIC_SEQ_CST);
}
static void *ask(void *arg) {
	while (!__atomic_load_n(&stop, __ATOMIC_SEQ_CST))
		if (__atomic_exchange_n(&open_, 0, __ATOMIC_SEQ_CST)) pthread_cancel(owner);
	return arg;
}
static int refused(void) {
	struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = call};
	struct stat tasks;
	timer_t t = &e;
	int i;
	errno = 0;
	if (timer_create(12345, &e, &t) != -1 || errno != EINVAL || t != (timer_t)&e) return 1;
	/* Its thread ends: two links are left and that of this thread. */
	for (i = 0; stat("/proc/self/task", &tasks), tasks.st_nlink > 3 && i < 1000; i++) usleep(1000);
	return i == 1000;
}
int main(void) {
	struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = call};
	timer_t t;
	pthread_t p;
	int last = -1, still = 0, n, kept;
	pid_t child = fork();
	if (!child) alarm(3), _exit(refused());
	waitpid(child, &kept, 0);
	if (timer_create(CLOCK_MONOTONIC, &e, &t)) return 1;
	pthread_create(&p, 0, ask, 0);
	timer_settime(t, 0, &(struct itimerspec){{0, 20000}, {0, 20000}}, 0);
	while ((n = __atomic_load_n(&calls, __ATOMIC_SEQ_CST)) < CALLS && still < 300) {
		usleep(10000);
		still = n == last ? still + 1 : 0;
		last = n;
	}
	__atomic_store_n(&stop, 1, __ATOMIC_SEQ_CST);
	pthread_join(p, 0);
	fprintf(stderr, "calls %d, of them to the end %d\n", n, returns);
	printf("wrong %d\n", (n < CALLS) + 2 * (kept != 0));
	fflush(stdout);
	/* The timer went away with its thread. */
	if (n < CALLS) _exit(0);
	timer_delete(t);
	return 0;
}
