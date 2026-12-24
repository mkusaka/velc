#ifndef VELC_SYS_UN_H
#define VELC_SYS_UN_H
#include <features.h>
#include <sys/socket.h>
struct sockaddr_un { sa_family_t sun_family; char sun_path[108]; };
#endif
