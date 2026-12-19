#ifndef VELC_SYS_RANDOM_H
#define VELC_SYS_RANDOM_H
#include <bits/types.h>
#define GRND_NONBLOCK 1
#define GRND_RANDOM 2
#define GRND_INSECURE 4
__VELC_BEGIN
ssize_t getrandom(void *, size_t, unsigned);
__VELC_END
#endif
