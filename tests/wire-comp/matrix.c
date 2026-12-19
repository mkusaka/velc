#define _GNU_SOURCE
#include <errno.h>
#include <resolv.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

static unsigned rows;
static void check(int ok){if(!ok){fprintf(stderr,"dn_comp row %u failed\n",rows);exit(72);}}
struct packet {unsigned char bytes[4096]; unsigned char *hint[16];size_t pos;};
static int emit(struct packet *p,const char *s,int space,int table_mode){
    size_t start=p->pos;unsigned char *out=p->bytes+start;
    unsigned char **a=table_mode ? p->hint:NULL;
    unsigned char **end=table_mode==1?p->hint+16:table_mode==2?p->hint+3:NULL;
    unsigned char before[289];check(space<=288 && start+sizeof before<sizeof p->bytes);
    memcpy(before,out,sizeof before);
    errno=73;int r=dn_comp(s,out,space,a,end);
    check(errno==73);
    if(r<0)check(!memcmp(before,out,sizeof before));
    else {
        check(0<r&&r<=space && !memcmp(out+r,before+r,sizeof before-(size_t)r));
        p->pos+=(size_t)r;
        char recovered[254];
        check(dn_expand(p->bytes,p->bytes+p->pos,out,recovered,sizeof recovered)==r);
        size_t l=strlen(s);if(l && s[l-1]=='.')l--;
        check(strlen(recovered)==l && !memcmp(s,recovered,l));
    }
    printf("%d:",r);
    if(r>0)for(int i=0;i<r;i++)printf("%02x",out[i]);
    for(unsigned j=0;j<16;j++){
        long delta=p->hint[j]?(long)(p->hint[j]-p->bytes):-1;
        printf(":%ld",delta);
    }
    puts("");++rows;return r;
}
static void packet(struct packet *p,size_t offset,int mode){
    memset(p,0,sizeof *p);
    memset(p->bytes,0xb7,sizeof p->bytes);
    p->hint[0]=p->bytes;p->pos=offset;
    if(!mode)return;
    int seed=mode==3?1:mode;
    check(emit(p,"alpha.test",288,seed)>0);
    check(emit(p,"beta.test",288,seed)>0);
    check(emit(p,"delta.beta.test",288,seed)>0);
    check(emit(p,"lab.Beta.test",288,seed)>0);
}
int main(void){
    const char *names[]={"alpha.test","beta.test.","omega.beta.test","delta.beta.test",
        "ALPHA.test","foo.TEST","lab.beta.test","something.lab.Beta.test","test","test.",
        "none.other","delta","",".","left..right",".left","left.."};
    int caps[]={-1,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,21,24,288};
    char big[256],shorter[67];
    for(unsigned i=0;i<253;i++)big[i]=(i&1)?'.':'a';
    big[253]=0;memset(shorter,'A',64);shorter[64]=0;
    for(int mode=0;mode<4;mode++){
        for(unsigned k=0;k<sizeof names/sizeof *names;k++)for(unsigned j=0;j<sizeof caps/sizeof *caps;j++){
            struct packet p;packet(&p,12,mode);
            emit(&p,names[k],caps[j],mode);
        }
        struct packet p;packet(&p,0,mode);
        emit(&p,big,254,mode);emit(&p,big,255,mode);emit(&p,big,256,mode);
        emit(&p,shorter,288,mode);shorter[63]=0;emit(&p,shorter,65,mode);shorter[63]='A';
    }
    long page=sysconf(_SC_PAGESIZE);check(page>=4096);
    unsigned char *p=mmap(NULL,page*2,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    check(p!=MAP_FAILED && !mprotect(p,page,PROT_READ|PROT_WRITE));
    for(int cap=0;cap<=15;cap++){
        unsigned char *dst=p+page-cap;
        memset(p,0xb7,(size_t)page);
        errno=73;int r=dn_comp("alpha.test",dst,cap,NULL,NULL);
        check(errno==73 && r==(cap>=12?12:-1));
        if(cap<12)for(int j=0;j<cap;j++)check(dst[j]==0xb7);
        printf("guard:%d:%d\n",cap,r);++rows;
    }
    check(!munmap(p,page*2));printf("rows=%u\n",rows);return 0;
}
