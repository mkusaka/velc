#include <pthread.h>
static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
int foreign(void);
int main(void) { return foreign() != 7 || pthread_mutex_lock(&m) || pthread_mutex_trylock(&m) != 16 || pthread_mutex_unlock(&m); }
