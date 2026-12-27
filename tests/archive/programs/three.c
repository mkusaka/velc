#include <pthread.h>
#include <semaphore.h>
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t c = PTHREAD_COND_INITIALIZER;
static pthread_barrier_t b;
static sem_t s;
static int go;
static void *run(void *p) {
	pthread_barrier_wait(&b);
	pthread_mutex_lock(&m); go = 1; pthread_cond_signal(&c); pthread_mutex_unlock(&m);
	sem_post(&s);
	return p;
}
int main(void) {
	pthread_t t;
	if (sem_init(&s, 0, 0) || pthread_barrier_init(&b, 0, 2) || pthread_create(&t, 0, run, 0)) return 1;
	pthread_barrier_wait(&b);
	pthread_mutex_lock(&m); while (!go) pthread_cond_wait(&c, &m); pthread_mutex_unlock(&m);
	return sem_wait(&s) | pthread_join(t, 0);
}
