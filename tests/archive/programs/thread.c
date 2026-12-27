#include <pthread.h>
static void *run(void *p) { return p; }
int main(void) { pthread_t t; void *r = 0; return pthread_create(&t, 0, run, 0) || pthread_join(t, &r) || r; }
