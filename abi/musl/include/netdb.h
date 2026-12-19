#ifndef VELC_NETDB_H
#define VELC_NETDB_H
#include <features.h>
#include <netinet/in.h>
#include <sys/socket.h>
#ifdef __VELC_POSIX
struct addrinfo {
 int ai_flags, ai_family, ai_socktype, ai_protocol;
 socklen_t ai_addrlen;
 struct sockaddr *ai_addr;
 char *ai_canonname;
 struct addrinfo *ai_next;
};
#define AI_PASSIVE 1
#define AI_CANONNAME 2
#define AI_NUMERICHOST 4
#define AI_V4MAPPED 8
#define AI_ALL 16
#define AI_ADDRCONFIG 32
#define AI_NUMERICSERV 1024
#define NI_NUMERICHOST 1
#define NI_NUMERICSERV 2
#define NI_NOFQDN 4
#define NI_NAMEREQD 8
#define NI_DGRAM 16
#define NI_NUMERICSCOPE 256
#define EAI_BADFLAGS (-1)
#define EAI_NONAME (-2)
#define EAI_AGAIN (-3)
#define EAI_FAIL (-4)
#define EAI_NODATA (-5)
#define EAI_FAMILY (-6)
#define EAI_SOCKTYPE (-7)
#define EAI_SERVICE (-8)
#define EAI_MEMORY (-10)
#define EAI_SYSTEM (-11)
#define EAI_OVERFLOW (-12)
__VELC_BEGIN
int getaddrinfo(const char *__restrict,const char *__restrict,const struct addrinfo *__restrict,struct addrinfo **__restrict);
void freeaddrinfo(struct addrinfo *);
int getnameinfo(const struct sockaddr *__restrict,socklen_t,char *__restrict,socklen_t,char *__restrict,socklen_t,int);
const char *gai_strerror(int);
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE) || defined(_POSIX_SOURCE) \
 || (defined(_POSIX_C_SOURCE) && _POSIX_C_SOURCE+0 < 200809L) \
 || (defined(_XOPEN_SOURCE) && _XOPEN_SOURCE+0 < 700)
int *__h_errno_location(void) __attribute__((const));
#define h_errno (*__h_errno_location())
#define HOST_NOT_FOUND 1
#define TRY_AGAIN 2
#define NO_RECOVERY 3
#define NO_DATA 4
#define NO_ADDRESS NO_DATA
#endif
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
void herror(const char *);
const char *hstrerror(int);
#endif
/* Legacy enumerators intentionally return no entries in pinned musl. */
struct hostent { char *h_name; char **h_aliases; int h_addrtype; int h_length; char **h_addr_list; };
#define h_addr h_addr_list[0]
struct netent { char *n_name; char **n_aliases; int n_addrtype; uint32_t n_net; };
void sethostent(int);
void endhostent(void);
struct hostent *gethostent(void);
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
int gethostbyname_r(const char *, struct hostent *, char *, size_t, struct hostent **, int *);
int gethostbyname2_r(const char *, int, struct hostent *, char *, size_t, struct hostent **, int *);
int gethostbyaddr_r(const void *, socklen_t, int, struct hostent *, char *, size_t, struct hostent **, int *);
#endif
void setnetent(int);
void endnetent(void);
struct netent *getnetent(void);
struct netent *getnetbyaddr(uint32_t,int);
struct netent *getnetbyname(const char *);
struct servent { char *s_name; char **s_aliases; int s_port; char *s_proto; };
void setservent(int);
void endservent(void);
struct servent *getservent(void);
struct servent *getservbyname(const char *, const char *);
struct servent *getservbyport(int, const char *);
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
int getservbyname_r(const char *,const char *,struct servent *,char *,size_t,struct servent **);
int getservbyport_r(int,const char *,struct servent *,char *,size_t,struct servent **);
#endif
struct protoent { char *p_name; char **p_aliases; int p_proto; };
void setprotoent(int);
void endprotoent(void);
struct protoent *getprotoent(void);
struct protoent *getprotobyname(const char *);
struct protoent *getprotobynumber(int);
__VELC_END
#endif
#endif
