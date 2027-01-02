#include <assert.h>
#include <crypt.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
static uint64_t ticks(void)
{
    struct timespec t;
    assert(!clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
int main(int argc,char **argv)
{
    static const unsigned lengths[]={0,1,11,16,48,55,56,63,64,65,127,128,256};
    const int timed=argc==2&&!strcmp(argv[1],"time");
    struct crypt_data state={0};
    char key[257];memset(key,'k',sizeof key);
    for(unsigned i=0;i<sizeof lengths/sizeof *lengths;i++) {
        unsigned n=lengths[i];key[n]=0;
        char *s=crypt_r(key,"$1$salt$",&state);
        assert(s&&strlen(s)==30&&!strncmp(s,"$1$salt$",8));
        printf("crypt_r/md5/key%u/%s",n,s+8);
        if(timed) {
            const unsigned reps=16;
            uint64_t start=ticks();
            for(unsigned j=0;j<reps;j++)s=crypt_r(key,"$1$salt$",&state);
            printf(" %" PRIu64 " %u",ticks()-start,reps);
            assert(s);
        }
        putchar('\n');
        key[n]='k';
    }
}
