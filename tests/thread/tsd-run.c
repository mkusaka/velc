#include <pthread.h>
int run_worker(void *(*func)(void *), void *context) {
    pthread_t t;
    int err = pthread_create(&t, 0, func, context);
    return err ? err : pthread_join(t, 0);
}
