#include <errno.h>
#include <netinet/ether.h>
#include <string.h>

static int (*volatile line_call)(const char *, struct ether_addr *, char *) = ether_line;
static int (*volatile name_call)(char *, const struct ether_addr *) = ether_ntohost;
static int (*volatile addr_call)(const char *, struct ether_addr *) = ether_hostton;

int main(void)
{
    const char *lines[]={"", "02:00:5e:10:00:00 fixture.invalid", "# comment", "not a line"};
    const int errors[]={0, EINVAL, ENOSYS, EDOM};
    struct record {
        char line[80];
        unsigned char left[8];
        struct ether_addr addr;
        unsigned char right[8];
        char hostname[256];
        unsigned char tail[8];
    } r, before;
    for (unsigned i=0; i<sizeof lines/sizeof *lines; ++i)
        for (unsigned j=0; j<sizeof errors/sizeof *errors; ++j) {
            memset(&r, (int)(0xa1+i), sizeof r);
            memcpy(r.line,lines[i],strlen(lines[i])+1);
            memcpy(r.hostname,"fixture.invalid",sizeof "fixture.invalid");
            memcpy(&before,&r,sizeof r);
            errno=errors[j];
            if (line_call(r.line,&r.addr,r.hostname)!=-1 ||
                errno!=errors[j] || memcmp(&r,&before,sizeof r)) return 1;
            if (name_call(r.hostname,&r.addr)!=-1 ||
                errno!=errors[j] || memcmp(&r,&before,sizeof r)) return 2;
            if (addr_call(r.hostname,&r.addr)!=-1 ||
                errno!=errors[j] || memcmp(&r,&before,sizeof r)) return 3;
        }
    return 0;
}
