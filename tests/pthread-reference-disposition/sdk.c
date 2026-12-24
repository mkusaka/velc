#include <pthread.h>
int (*a)(void) = pthread_getconcurrency;
int (*b)(int) = pthread_setconcurrency;
int (*c)(const pthread_mutex_t *, int *) = pthread_mutex_getprioceiling;
int (*d)(pthread_mutex_t *, int, int *) = pthread_mutex_setprioceiling;
