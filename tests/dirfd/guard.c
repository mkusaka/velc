#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

extern size_t velc_test_dir_record(const unsigned char *,size_t,size_t,size_t);
int main(void) {
    unsigned char *m=mmap(NULL,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (m==MAP_FAILED || mprotect(m+4096,4096,PROT_NONE)) return 104;
    unsigned char *small=m+4096-24;
    memset(small,0,24); small[16]=24; small[19]='a';
    if (velc_test_dir_record(small,24,0,24)!=24 ||
        velc_test_dir_record(small+5,19,0,19)!=0 ||
        velc_test_dir_record(small,24,SIZE_MAX,24)!=0 ||
        velc_test_dir_record(small,24,0,SIZE_MAX)!=0 ||
        velc_test_dir_record(small,24,1,24)!=0) return 105;
    small[16]=25;
    if (velc_test_dir_record(small,24,0,24)!=0) return 106;
    small[16]=24; small[19]=0;
    if (velc_test_dir_record(small,24,0,24)!=0) return 107;
    unsigned char *large=m+4096-280;
    memset(large,'A',280); large[16]=24;large[17]=1;
    if (velc_test_dir_record(large,280,0,280)!=0) return 108; /* no NUL */
    large[274]=0; /* legal final name byte: header plus 255-byte name. */
    if (velc_test_dir_record(large,280,0,280)!=280 ||
        velc_test_dir_record(large,280,0,279)!=0 ||
        velc_test_dir_record(large,280,0,24)!=0) return 109;
    unsigned char *longer=m+4096-2048; /* a name of 1024 bytes and more */
    memset(longer,'B',2048); longer[16]=0; longer[17]=8;
    if (velc_test_dir_record(longer,2048,0,2048)!=0) return 112;
    longer[19+1024]=0;
    if (velc_test_dir_record(longer,2048,0,2048)!=2048) return 113;
    if (munmap(m,8192)) return 110;
    static const char s[]="dirent guard: valid records and malformed shapes passed\n";
    if (write(1,s,sizeof s-1)!=(ssize_t)(sizeof s-1)) return 111;
    return 0;
}
