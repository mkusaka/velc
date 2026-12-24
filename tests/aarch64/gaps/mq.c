#define ERRNO_ON_FAILURE 1
#include "gaps.h"
#include <mqueue.h>
#include <semaphore.h>
#include <pthread.h>
static sem_t sem; static volatile int value, sig, code; static volatile long stack;
static void notify(union sigval v) { value = v.sival_int; size_t n = 0; pthread_attr_t a; pthread_getattr_np(pthread_self(), &a); pthread_attr_getstacksize(&a, &n); stack = n; sem_post(&sem); }
static void handler(int s, siginfo_t *i, void *c) { (void)c; sig = s; value = i->si_value.sival_int; code = i->si_code; }
int main(void)
{
	char name[40], buf[64]; snprintf(name, sizeof name, "/gap%d", getpid()); struct mq_attr at = {.mq_maxmsg = 4, .mq_msgsize = 64}; sem_init(&sem, 0, 0);
	mqd_t q = mq_open(name, O_CREAT | O_RDWR, 0600, &at); mq_unlink(name); struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = notify, .sigev_value.sival_int = 5};
	R("notify thread", mq_notify(q, &e)); R("busy", mq_notify(q, &e)); mq_send(q, "x", 1, 0); sem_wait(&sem); printf("value %d\n", value); mq_receive(q, buf, 64, 0);
	pthread_attr_t a; pthread_attr_init(&a); pthread_attr_setstacksize(&a, 200000); e.sigev_notify_attributes = &a; e.sigev_value.sival_int = 6; R("notify attr", mq_notify(q, &e)); mq_send(q, "x", 1, 0); sem_wait(&sem); printf("value %d stack %d\n", value, stack >= 200000); mq_receive(q, buf, 64, 0);
	for (int i = 0; i < 30; i++) { e.sigev_value.sival_int = i; if (mq_notify(q, &e)) printf("round %d errno %d\n", i, errno); mq_send(q, "x", 1, 0); sem_wait(&sem); if (value != i) printf("wrong\n"); mq_receive(q, buf, 64, 0); }
	R("notify again", mq_notify(q, &e)); R("remove", mq_notify(q, 0)); R("remove twice", mq_notify(q, 0));
	struct sigaction sa = {.sa_sigaction = handler, .sa_flags = SA_SIGINFO}; sigaction(SIGUSR1, &sa, 0); struct sigevent s = {.sigev_notify = SIGEV_SIGNAL, .sigev_signo = SIGUSR1, .sigev_value.sival_int = 9};
	R("notify signal", mq_notify(q, &s)); mq_send(q, "x", 1, 0); while (!sig) usleep(1000); printf("signal %d value %d code %d\n", sig, value, code); mq_receive(q, buf, 64, 0); s.sigev_notify = SIGEV_NONE; R("notify none", mq_notify(q, &s)); s.sigev_notify = 77; R("bad kind", mq_notify(q, &s)); s.sigev_notify = SIGEV_SIGNAL; s.sigev_signo = 200; R("bad signal", mq_notify(q, &s));
	mq_close(q); R("closed signal", mq_notify(q, &s)); R("closed thread", mq_notify(q, &e)); R("closed null", mq_notify(q, 0)); int fd = open("/dev/null", O_RDWR); R("not a queue", mq_notify(fd, &e)); close(fd); fd = dup(0); printf("fd leak %d\n", fd != q); close(fd);
}
